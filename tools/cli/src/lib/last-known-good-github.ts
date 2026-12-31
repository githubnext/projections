// Reads a commit's runs of the Projections workflow from GitHub with `gh`, for `commitVerdict`
// (last-known-good.ts): the workflow that moves `last-known-good` and `tools version --at` both use it.
import {spawnSync} from 'node:child_process'
import {mkdtempSync, readFileSync, rmSync} from 'node:fs'
import {tmpdir} from 'node:os'
import {join} from 'node:path'
import {gitOutputBytes, runLookupTimeoutMs} from '../constants.ts'
import {arrayOf, either, isNumber, isString, shape, type Guard} from './guards.ts'
import {fullRunEvents, type CommitRun, type RunJob} from './last-known-good.ts'

/** The Projections workflow's file, whose runs decide whether a commit is good. */
export const ciWorkflow = 'ci.yml'

/** Runs `gh api --paginate` with a `--jq` filter that prints one JSON value per line, and parses each. */
function ghLines(path: string, filter: string, cwd: string | undefined): unknown[] {
  const run = spawnSync('gh', ['api', '--paginate', path, '--jq', filter], {
    ...(cwd === undefined ? {} : {cwd}),
    encoding: 'utf8',
    timeout: runLookupTimeoutMs,
    maxBuffer: gitOutputBytes,
  })
  if (run.error) throw new Error(`gh couldn't run (${run.error.message}): install it and sign in with gh auth login`)
  if (run.status !== 0) throw new Error(`gh api ${path} failed: ${run.stderr.trim() || `exit ${run.status ?? 'unknown'}`}`)
  return run.stdout
    .split('\n')
    .filter(line => line.trim())
    .map(line => JSON.parse(line) as unknown)
}

const isListedRun = shape({id: isNumber, event: isString, status: isString})

/** The saved plan's reasons the run ran everything (`CiPlan.full`): none for a smoke run. */
const isPlanFile = shape({plan: shape({full: arrayOf(isString)})})

/**
 * Whether a completed push run ran everything, from its `ci-plan` artifact (tools/scripts/ci-plan.mjs), as the release
 * approval reads it: a push runs only a smoke set unless its change, or its branch, calls for everything.
 */
function pushRanEverything(repository: string, run: number, cwd: string | undefined): boolean {
  const directory = mkdtempSync(join(tmpdir(), 'ci-plan-'))
  try {
    const download = spawnSync('gh', ['run', 'download', String(run), '--repo', repository, '--name', 'ci-plan', '--dir', directory], {
      ...(cwd === undefined ? {} : {cwd}),
      encoding: 'utf8',
      timeout: runLookupTimeoutMs,
    })
    if (download.status !== 0) return false
    const saved: unknown = JSON.parse(readFileSync(join(directory, 'ci-plan.json'), 'utf8'))
    return isPlanFile(saved) && saved.plan.full.length > 0
  } catch {
    return false
  } finally {
    rmSync(directory, {recursive: true, force: true})
  }
}

const isRunJob: Guard<RunJob> = shape({name: isString, conclusion: either(isString, (value: unknown): value is null => value === null)})

/**
 * Every run of the Projections workflow on `commit` in `repository` (`owner/name`) except pull requests' (which run a
 * merge commit, not this one), each with the jobs of all its attempts.
 */
export function ghCommitRuns(repository: string, commit: string, cwd?: string): CommitRun[] {
  const runs = ghLines(
    `repos/${repository}/actions/workflows/${ciWorkflow}/runs?head_sha=${commit}&per_page=100`,
    '.workflow_runs[] | {id, event, status}',
    cwd,
  ).filter(isListedRun)
  return runs
    .filter(run => run.event !== 'pull_request')
    .map(run => ({
      ...run,
      full:
        fullRunEvents.has(run.event) || (run.event === 'push' && run.status === 'completed' && pushRanEverything(repository, run.id, cwd)),
      jobs: ghLines(`repos/${repository}/actions/runs/${run.id}/jobs?filter=all&per_page=100`, '.jobs[] | {name, conclusion}', cwd).filter(
        isRunJob,
      ),
    }))
}
