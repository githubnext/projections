// `tools version --at <commit>`: prepares a release at a known good commit (docs/maintainers/releasing.md). It checks
// the commit's own CI runs (lib/last-known-good.ts), switches to a new `release/<version>` branch there, and undoes
// that when the bump stops before changing anything.
import {parse} from 'yaml'
import {shortCommitLength} from '../constants.ts'
import {workspaceVersion} from '../lib/ci-release.ts'
import {isRecord} from '../lib/guards.ts'
import {commitVerdict, type CommitRun} from '../lib/last-known-good.ts'
import {ghCommitRuns} from '../lib/last-known-good-github.ts'
import {git} from '../lib/repo.ts'
import {feedbackRepository} from './feedback.ts'
import {UsageError} from './work/change-set.ts'

/** What `--at` needs from `tools version`'s options. */
export interface AtOptions {
  offline?: boolean | undefined
  runs?: ((commit: string) => CommitRun[]) | undefined
}

/** Where `--at` prepared the release: the commit, its new branch, and the commit's full runs that passed. */
export interface PreparedAt {
  commit: string
  branch: string
  runs: number[]
  /** The branch, or detached commit, it switched from. */
  from?: string
  /** Whether the cut's own `ci.yml` runs on a push to a release branch; an older cut's doesn't, so its run is started by hand. */
  pushRuns?: boolean
}

/** A value's property, when the value is an object. */
const field = (value: unknown, key: string): unknown => (isRecord(value) ? value[key] : undefined)

/** Whether a workflow's push trigger (`on.push.branches`) includes release branches, read as YAML. */
export function pushesReleaseBranches(workflow: string): boolean {
  let parsed: unknown
  try {
    parsed = parse(workflow)
  } catch {
    return false
  }
  const branches = field(field(field(parsed, 'on'), 'push'), 'branches')
  return Array.isArray(branches) && branches.some(branch => typeof branch === 'string' && branch.startsWith('release/'))
}

/** The commit's CI runs, read with `gh`, or a usage error saying why they couldn't be. */
function commitRuns(root: string, commit: string, options: AtOptions): CommitRun[] {
  if (options.runs) return options.runs(commit)
  try {
    return ghCommitRuns(feedbackRepository(root), commit, root)
  } catch (error) {
    throw new UsageError(
      `Couldn't read ${commit.slice(0, shortCommitLength)}'s CI runs: ${error instanceof Error ? error.message : String(error)}`,
      'A server error from GitHub (HTTP 5xx) passes: prepare again. Otherwise check that gh is installed and signed in (gh auth status). Nothing was changed',
    )
  }
}

/**
 * With --at: checks that the commit is on origin/main and known good and that the working tree is clean, then switches
 * to a new `release/<version>` branch at it, before anything else changes. A usage error otherwise.
 */
export function prepareAt(root: string, at: string, version: string, options: AtOptions): PreparedAt {
  if (options.offline) {
    throw new UsageError(
      "--at reads the commit's CI runs on GitHub, so it can't run with --offline",
      'Drop --offline, or --at for a local preview',
    )
  }
  const commit = git(root, ['rev-parse', '--verify', '--quiet', `${at}^{commit}`])
  if (!commit) throw new UsageError(`${at} isn't a commit here`, 'Fetch it first: git fetch origin main last-known-good')
  const short = commit.slice(0, shortCommitLength)
  if (git(root, ['merge-base', '--is-ancestor', commit, 'origin/main']) === undefined) {
    throw new UsageError(
      `${at} (${short}) isn't on origin/main`,
      'A release is prepared at a commit on main: git fetch origin main, then pick one',
    )
  }
  if (workspaceVersion(git(root, ['show', `${commit}:./Cargo.toml`]) ?? '') === version) {
    throw new UsageError(
      `${at} (${short}) is already at ${version}`,
      'A release is cut at a commit before its bump: name the next version, or an earlier commit. Nothing was changed',
    )
  }
  if (git(root, ['status', '--porcelain']) !== '') {
    throw new UsageError('The working tree has changes, or git status failed', 'Commit or stash them first: --at switches to a new branch')
  }
  const branch = `release/${version}`
  if (git(root, ['rev-parse', '--verify', '--quiet', `refs/heads/${branch}`]) !== undefined) {
    throw new UsageError(`${branch} already exists`, `Delete it, or switch to it and run npm run tools -- version ${version} there`)
  }
  const verdict = commitVerdict(commitRuns(root, commit, options))
  if (!verdict.good) {
    throw new UsageError(
      `${short} isn't known good: ${verdict.reason ?? 'unknown'}`,
      'Pick a commit with a green full run and no failed run, such as origin/last-known-good after git fetch, or run the Projections workflow on it (gh workflow run ci.yml --ref <branch>): nothing was changed',
    )
  }
  const from = git(root, ['symbolic-ref', '--quiet', '--short', 'HEAD']) ?? git(root, ['rev-parse', 'HEAD'])
  if (git(root, ['switch', '--quiet', '--create', branch, commit]) === undefined) {
    throw new UsageError(`Couldn't create ${branch} at ${short}`, 'Check git status, then prepare again')
  }
  const pushRuns = pushesReleaseBranches(git(root, ['show', `${commit}:.github/workflows/ci.yml`]) ?? '')
  return {commit, branch, runs: verdict.passed, pushRuns, ...(from === undefined ? {} : {from})}
}

/** How a prepared release goes up: its branch's push, and its full run started by hand when the cut's CI won't on push. */
export function pushSteps(at: PreparedAt): string[] {
  const push = `git push -u origin ${at.branch}`
  if (at.pushRuns) {
    return [push]
  } else {
    return [push, `gh workflow run ci.yml --ref ${at.branch}  # the cut's ci.yml doesn't run on release-branch pushes: start its full run`]
  }
}

/** A commit ID, which `--at` started from when HEAD was detached rather than on a branch. */
const detachedFrom = /^(?:[0-9a-f]{40}|[0-9a-f]{64})$/u

/** Undoes `prepareAt` when the bump stops before changing anything: back to where it started, without the branch. */
export function unprepareAt(root: string, at: PreparedAt): void {
  if (at.from === undefined) return
  const back = detachedFrom.test(at.from) ? ['switch', '--quiet', '--detach', at.from] : ['switch', '--quiet', at.from]
  if (git(root, back) !== undefined) git(root, ['branch', '--quiet', '-D', at.branch])
}
