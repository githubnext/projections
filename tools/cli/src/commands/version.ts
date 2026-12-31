// `tools version`: the release version every shipped manifest carries (docs/maintainers/releasing.md). Without a
// version it checks them, against a release tag with --tag; with one it sets them all, assembles the changelog
// fragments into CHANGELOG.md (changelog.d/README.md), crediting each entry's outside authors as GitHub has them
// (changelog-credit.ts; --offline leaves the credit unresolved), then checks, its release notes' length among them.
// With --at, it first checks that the commit is known good (lib/last-known-good.ts) and branches release/<version> there.
import {changelogFile, readFragments, type Fragment} from '../lib/changelog.ts'
import {CreditError, creditFragments, creditHint, type CreditLookup} from '../lib/changelog-credit.ts'
import {ghCreditLookup} from '../lib/changelog-credit-github.ts'
import {foldFragments} from '../lib/changelog-notes.ts'
import {isVersion, readRelease, tagVersion, type VersionProblem} from '../lib/release.ts'
import {setReleaseVersion} from '../lib/release-bump.ts'
import {pendingRemovals} from '../lib/pending-removals.ts'
import {versionProblems} from '../lib/release-check.ts'
import {releaseNotesReport} from '../lib/release-notes.ts'
import {commitVerdict, type CommitRun} from '../lib/last-known-good.ts'
import {ghCommitRuns} from '../lib/last-known-good-github.ts'
import {git} from '../lib/repo.ts'
import {shortCommitLength} from '../constants.ts'
import {feedbackRepository} from './feedback.ts'
import {UsageError} from './work/change-set.ts'

/** Looks pull requests up in this repository on GitHub with `gh`, saying so on stderr before each request. */
export function creditLookup(root: string): CreditLookup {
  return numbers =>
    ghCreditLookup(root, feedbackRepository(root), line => {
      process.stderr.write(`${line}\n`)
    })(numbers)
}

export interface VersionOptions {
  set?: string | undefined
  tag?: string | undefined
  /** Fold without looking credit up, marking it unresolved: a local preview, which the `changelog` gate keeps from merging. */
  offline?: boolean | undefined
  /** How the fold looks pull requests up: `gh`, unless a test says otherwise. */
  lookup?: CreditLookup | undefined
  /** With a version: prepare it at this commit, which must be known good, on a new `release/<version>` branch. */
  at?: string | undefined
  /** How `--at` reads a commit's CI runs: `gh`, unless a test says otherwise. */
  runs?: ((commit: string) => CommitRun[]) | undefined
}

/** Where `--at` prepared the release: the commit, its new branch, and the commit's full runs that passed. */
export interface PreparedAt {
  commit: string
  branch: string
  runs: number[]
  /** The branch, or detached commit, it switched from. */
  from?: string
}

/** The commit's CI runs, read with `gh`, or a usage error saying why they couldn't be. */
function commitRuns(root: string, commit: string, options: VersionOptions): CommitRun[] {
  if (options.runs) return options.runs(commit)
  try {
    return ghCommitRuns(feedbackRepository(root), commit, root)
  } catch (error) {
    throw new UsageError(
      `Couldn't read ${commit.slice(0, shortCommitLength)}'s CI runs: ${error instanceof Error ? error.message : String(error)}`,
      'Install gh and sign in with gh auth login, then prepare again: nothing was changed',
    )
  }
}

/**
 * With --at: checks that the commit is on origin/main and known good and that the working tree is clean, then switches
 * to a new `release/<version>` branch at it, before anything else changes. A usage error otherwise.
 */
function prepareAt(root: string, at: string, version: string, options: VersionOptions): PreparedAt {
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
  return {commit, branch, runs: verdict.passed, ...(from === undefined ? {} : {from})}
}

/** A commit ID, which `--at` started from when HEAD was detached rather than on a branch. */
const detachedFrom = /^(?:[0-9a-f]{40}|[0-9a-f]{64})$/u

/** Undoes `prepareAt` when the bump stops before changing anything: back to where it started, without the branch. */
function unprepareAt(root: string, at: PreparedAt): void {
  if (at.from === undefined) return
  const back = detachedFrom.test(at.from) ? ['switch', '--quiet', '--detach', at.from] : ['switch', '--quiet', at.from]
  if (git(root, back) !== undefined) git(root, ['branch', '--quiet', '-D', at.branch])
}

/** The fragments `set` folds, credited, or a usage error naming every problem before anything changes. */
function creditedFragments(root: string, options: VersionOptions): Fragment[] {
  const {fragments, problems} = readFragments(root)
  if (problems.length) {
    const [first] = problems
    throw new UsageError(
      `${problems.length} changelog fragment problem(s), first ${first?.file ?? ''}${first?.line === undefined ? '' : `:${first.line}`}: ${first?.message ?? ''}`,
      'Fix them (npm run tools -- changelog lists them all), then bump again: nothing was changed',
    )
  }
  try {
    return creditFragments(root, fragments, options.offline ? {offline: true} : {lookup: options.lookup ?? creditLookup(root)})
  } catch (error) {
    if (!(error instanceof CreditError)) throw error
    throw new UsageError(`Changelog credit can't be resolved:\n${error.message}`, creditHint)
  }
}

export interface VersionReport {
  status: 'pass' | 'fail'
  version: string
  tag?: string
  released: {crates: number; workspaces: number}
  changed?: string[]
  /** With --at: where the release was prepared. */
  at?: PreparedAt
  /** With a version: how many changelog fragments became its notes in CHANGELOG.md. */
  notes?: number
  problems: VersionProblem[]
  next: string[]
}

/** What a version check or bump found, for what to do next. */
interface VersionOutcome {
  set: string | undefined
  tag: string | undefined
  version: string | undefined
  /** Whether the release's notes are too long for a GitHub release. */
  notesTooLong: boolean
  failed: boolean
  changed: string[] | undefined
  /** Whether changelog.d/ had fragments to assemble into the release's notes. */
  noted: boolean
}

/**
 * What to do after a version check or bump: shorten notes too long for the release, else set the version every
 * manifest shares, else review the bump and commit it, else nothing.
 */
function versionNext(outcome: VersionOutcome): string[] {
  const {set, tag, version, changed} = outcome
  if (outcome.notesTooLong) {
    return [`# Shorten CHANGELOG.md's notes as the problem says, then check again: npm run tools -- changelog ${set ?? ''}`]
  }
  if (outcome.failed) return [`npm run tools -- version ${tag ? tagVersion(tag) : (version ?? '<version>')}  # sets every shipped manifest`]
  if (!(changed?.length !== undefined && changed.length > 0)) return []
  return [
    ...(set !== undefined && !outcome.noted
      ? ['# changelog.d/ had no fragments, so CHANGELOG.md has no notes for this version']
      : ['# Review and edit CHANGELOG.md: write an intro, and check each section reads well']),
    'npm ci',
    'cargo check --workspace --locked',
    'git commit -am "Release <version>"',
  ]
}

export function versionReport(root: string, options: VersionOptions): VersionReport {
  if (options.tag !== undefined && !tagVersion(options.tag)) throw new UsageError(`${options.tag} is not a release tag such as v0.1.0`)
  if (options.set !== undefined && !isVersion(options.set)) {
    throw new UsageError(`${options.set} is not a release version`, 'MAJOR.MINOR.PATCH, optionally with a prerelease: 0.2.0, 0.2.0-beta.1')
  }
  if (options.at !== undefined && options.set === undefined) {
    throw new UsageError('--at prepares a release, so it needs a version', 'npm run tools -- version <version> --at <commit>')
  }
  // --at switches to the release branch first, so everything after reads the commit the release is prepared at.
  const at = options.at === undefined || options.set === undefined ? undefined : prepareAt(root, options.at, options.set, options)
  // Everything that can stop the bump, credit lookups included, runs before it changes anything.
  let fragments: Fragment[]
  try {
    const pending = options.set === undefined ? [] : pendingRemovals(root, options.set)
    if (pending.length) {
      throw new UsageError(
        `${options.set} is a major release, but ${pending.length} schema field(s) still await removal:\n${pending.map(problem => `${problem.file}${problem.line === undefined ? '' : `:${problem.line}`}: ${problem.message}`).join('\n')}`,
        "Ship each schema's next major without them and empty the ledger (decision 0093), then bump again: nothing was changed",
      )
    }
    fragments = options.set === undefined ? [] : creditedFragments(root, options)
  } catch (error) {
    // Nothing has changed yet, so a stop here leaves the checkout as --at found it.
    if (at !== undefined) unprepareAt(root, at)
    throw error
  }
  const bumped = options.set === undefined ? undefined : setReleaseVersion(root, options.set)
  const notes = options.set === undefined ? [] : foldFragments(root, options.set, fragments)
  const changed = bumped === undefined ? undefined : [...bumped, ...notes]
  const {version, crates, workspaces} = readRelease(root)
  const problems = versionProblems(root, options.tag)
  // The bump is the last step before tagging, so the place to find notes too long for a GitHub release.
  const notesProblems = options.set === undefined ? [] : releaseNotesReport(root, options.set).problems
  problems.push(...notesProblems.map(({file = changelogFile, line, message}) => ({file, ...(line === undefined ? {} : {line}), message})))
  const steps = versionNext({
    set: options.set,
    tag: options.tag,
    version,
    notesTooLong: notesProblems.length > 0,
    failed: problems.length > 0,
    changed,
    noted: notes.length > 0,
  })
  // A prepared release goes up as the version pull request from its branch.
  const next = at !== undefined && steps.some(step => step.startsWith('git commit')) ? [...steps, `git push -u origin ${at.branch}`] : steps
  return {
    status: problems.length ? 'fail' : 'pass',
    version: version ?? 'none',
    ...(options.tag === undefined ? {} : {tag: options.tag}),
    released: {
      crates: crates.filter(crate => crate.released).length,
      workspaces: workspaces.filter(workspace => workspace.released).length,
    },
    ...(changed === undefined ? {} : {changed}),
    ...(at === undefined ? {} : {at: {commit: at.commit, branch: at.branch, runs: at.runs}}),
    ...(options.set === undefined ? {} : {notes: Math.max(notes.length - 1, 0)}),
    problems,
    next,
  }
}
