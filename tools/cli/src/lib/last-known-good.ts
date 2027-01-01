// Which runs of the Projections workflow (`ci.yml`) make a commit known good (docs/maintainers/last-known-good.md). The
// workflow that moves the `last-known-good` branch (tools/scripts/last-known-good.mjs) and `tools version --at` both
// decide with it, so they can't disagree about a commit.

/** One job of a run, from any of its attempts. */
export interface RunJob {
  name: string
  /** `success`, `failure`, `skipped`, `cancelled`, `timed_out`…; null while it runs. */
  conclusion: string | null
}

/** One run of the Projections workflow on a commit, with the jobs of every attempt. */
export interface CommitRun {
  id: number
  /** What started it: `schedule`, `workflow_dispatch` or `push` on `main`. */
  event: string
  /** `completed` once every job has finished. */
  status: string
  /** Whether it ran everything: a nightly or manual run, or a push whose plan was full (its `ci-plan` artifact). */
  full: boolean
  jobs: RunJob[]
}

/**
 * Jobs whose result doesn't decide whether a commit is good: `ci-ok` and `ci-miss` only summarize the other jobs,
 * `renderer-coverage` only reports, and `advisories` scans the whole lockfile against advisories published since, which
 * says nothing about the commit's own code (decision 0227).
 */
export const ignoredJobs: ReadonlySet<string> = new Set(['ci-ok', 'ci-miss', 'renderer-coverage', 'advisories'])

/** The job that plans a run: it must succeed, since every other job can be skipped when it doesn't. */
const planJob = 'changes'

/** Events whose runs are always full runs, everything on every platform (CONTRIBUTING.md#what-ci-runs). */
export const fullRunEvents: ReadonlySet<string> = new Set(['schedule', 'workflow_dispatch'])

/** Job conclusions that don't stop a commit from being good: a skipped job was left out by the run's plan. */
const passingConclusions: ReadonlySet<string> = new Set(['success', 'skipped'])

/**
 * The jobs that keep a run from being green: the plan unless it succeeded, and every other job, in any attempt, that
 * neither passed nor was skipped. A job that failed and then passed on a re-run still counts: a failing check is
 * evidence (AGENTS.md).
 */
export function blockingJobs(jobs: readonly RunJob[]): string[] {
  const blocking = new Set<string>()
  if (!jobs.some(job => job.name === planJob)) blocking.add(planJob)
  for (const job of jobs) {
    if (ignoredJobs.has(job.name)) continue
    if (job.name === planJob && job.conclusion !== 'success') blocking.add(job.name)
    else if (!passingConclusions.has(job.conclusion ?? '')) blocking.add(job.name)
  }
  return [...blocking]
}

/** The jobs of a run still in progress that already failed, in this attempt or an earlier one; unfinished ones wait. */
function concludedFailures(jobs: readonly RunJob[]): string[] {
  return [
    ...new Set(
      jobs
        .filter(job => job.conclusion !== null && !ignoredJobs.has(job.name) && !passingConclusions.has(job.conclusion))
        .map(job => job.name),
    ),
  ]
}

/** Whether a commit is known good, and the runs that say so or say otherwise. */
export interface CommitVerdict {
  good: boolean
  /** Completed full runs with no blocking job. */
  passed: number[]
  /** Completed runs, of any event, with a blocking job, and those jobs. */
  failed: {id: number; event: string; jobs: string[]}[]
  /** Why the commit isn't known good, when it isn't. */
  reason?: string
}

/**
 * A commit is known good when a full run of it finished green and no run of it, full or not, has a failed job in any
 * attempt. A run still in progress can't make it good, but a job it already failed, in this attempt or an earlier one,
 * still counts.
 */
export function commitVerdict(runs: readonly CommitRun[]): CommitVerdict {
  const completed = runs.filter(run => run.status === 'completed')
  const failed = runs.flatMap(run => {
    const jobs = run.status === 'completed' ? blockingJobs(run.jobs) : concludedFailures(run.jobs)
    return jobs.length ? [{id: run.id, event: run.event, jobs}] : []
  })
  const passed = completed.filter(run => run.full && blockingJobs(run.jobs).length === 0).map(run => run.id)
  if (failed.length) {
    const [first] = failed
    return {good: false, passed, failed, reason: `run ${first?.id ?? ''} (${first?.event ?? ''}) failed: ${first?.jobs.join(', ') ?? ''}`}
  } else if (!passed.length) {
    return {good: false, passed, failed, reason: 'no full run of it has finished green'}
  } else {
    return {good: true, passed, failed}
  }
}

/** How the branch moves to a commit: created, fast-forwarded, already there, or left where it is. */
export type BranchMove = {action: 'create'} | {action: 'forward'; from: string} | {action: 'none'; reason: string}

/**
 * How `last-known-good` moves to a good commit on `main`, given where it points now (undefined when it doesn't exist)
 * and how the commit compares with it (GitHub's compare status of `current...commit`). It only ever moves forward.
 */
export function branchMove(commit: string, current: string | undefined, comparison: string | undefined): BranchMove {
  if (current === undefined) return {action: 'create'}
  else if (current === commit) return {action: 'none', reason: 'it already points at this commit'}
  else if (comparison === 'ahead') return {action: 'forward', from: current}
  else return {action: 'none', reason: `this commit isn't ahead of it (${comparison ?? 'unknown'}), and it never moves back`}
}
