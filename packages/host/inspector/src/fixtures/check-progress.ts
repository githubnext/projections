import type {CheckId, CheckProgress, CheckResult} from '@githubnext/projections-renderer-testing'
import {checkTitles} from '@githubnext/projections-renderer-testing'

/** The callbacks a check run reports its progress through (`CheckOptions`), and what they recorded. */
export interface CheckProgressRun {
  onLoaded: (durationMs: number) => void
  onStart: (id: CheckId) => void
  onResult: (result: CheckResult) => void
  /** Marks the run ended, with why it threw if it did. */
  end: (error?: unknown) => void
}

/**
 * The progress of the latest check run the stage started without waiting (`StageApi.startChecks`), so a caller that
 * holds the checks to a time, `projections check`, can still say which finished and which one was running when the
 * time ran out, rather than losing them all.
 */
export class CheckProgressTracker {
  private progress: CheckProgress = {checks: 0, firstRenderMs: null, finished: [], times: [], running: null, done: true, error: null}
  /** When the latest run's running check started: each run keeps its own, so a replaced run's callbacks can't move it. */
  private runningSince = (): number => Date.now()

  /** Starts recording a new run of `checks` checks, forgetting the last. */
  start(checks: number): CheckProgressRun {
    const progress: CheckProgress = {checks, firstRenderMs: null, finished: [], times: [], running: null, done: false, error: null}
    const began = Date.now()
    let since = began
    this.progress = progress
    this.runningSince = () => since
    return {
      onLoaded: durationMs => {
        progress.firstRenderMs = durationMs
      },
      onStart: id => {
        since = Date.now()
        progress.running = {id, title: checkTitles[id], elapsedMs: 0, startMs: since - began}
      },
      onResult: result => {
        progress.finished.push(result)
        progress.times.push({startMs: since - began, endMs: Date.now() - began})
        progress.running = null
      },
      end: error => {
        progress.done = true
        progress.running = null
        if (error !== undefined) progress.error = error instanceof Error ? error.message : String(error)
      },
    }
  }

  /** The latest run's progress, the running check's time counted to now. */
  current(): CheckProgress {
    const {running} = this.progress
    return {...this.progress, running: running && {...running, elapsedMs: Date.now() - this.runningSince()}}
  }
}
