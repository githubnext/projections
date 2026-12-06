import {appendFileSync} from 'node:fs'
import type {FullResult, Reporter, Suite, TestCase, TestResult} from '@playwright/test/reporter'

/**
 * Playwright's WebKit on Apple silicon sometimes runs a WebAssembly function's new BBQ or OMG tier while JavaScriptCore
 * is still publishing it: a crash report shows a Worker executing zeroed code at the new entrypoint while a Wasm
 * compiler thread is in `CalleeGroup::installOptimizedCallee`, synchronizing the other threads' instruction streams.
 * What the Worker then runs is undefined: the web process dies of `SIGILL`, a module traps where its code can't (out
 * of bounds memory, a `call_indirect` signature mismatch, `unreachable`), or it returns wrong results without
 * trapping (a rules file rejected with nonsense diagnostics, circle areas off their weights). So no error text tells it
 * apart. x86 orders instruction fetches itself, so CI's Linux WebKit never does it, and WebKit replaced that
 * publication on 2026-12-01 (WebKit/WebKit@afd0f3c4431e, "Publish Wasm tiers through patchable entry gates without
 * cross-thread instruction-cache barriers"), after the latest WebKit build Playwright has released. Nor can a test turn
 * tier-up off: JavaScriptCore on macOS takes its options from the web process's environment, which Playwright's WebKit
 * launches through launchd without the runner's, or from a configuration file its embedder doesn't enable. Each page
 * that loads a scenario compiles the engine, the default comparator and the rules interpreter and tiers them up again,
 * so a run of hundreds of tests meets it now and then.
 *
 * Until Playwright ships that WebKit, WebKit projects there retry a failed test once (`webkitWasmRetries`), and the
 * reporter this module exports by default accepts a test that failed and then passed on that retry, listing it in the
 * job summary with its first error. It fails the run for a test that timed out and then passed (a hang is a different
 * problem, githubnext/projections#151) and for any retry elsewhere. A real bug fails the retry too, and keeps failing in
 * Chromium and Linux WebKit, which never retry. Remove both once Playwright's WebKit includes the fix.
 */
export const webkitWasmAffected = process.platform === 'darwin' && process.arch === 'arm64'

/** Retries for a WebKit project: one where its Wasm tier-up can miscompile, none elsewhere. */
export const webkitWasmRetries = webkitWasmAffected ? 1 : 0

/**
 * What a run makes of a test: `passed` when it passed (or was skipped) without a retry; `flaky-passed` when it failed and
 * then passed on its retry in WebKit where the tier-up bug runs; `red` when it failed every attempt, timed out or was
 * interrupted before passing, or needed a retry anywhere else.
 */
export type RetryVerdict = 'passed' | 'flaky-passed' | 'red'

/** Whether a test runs in WebKit: its project's browser. */
function inWebKit(test: Pick<TestCase, 'parent'>): boolean {
  const use = test.parent.project()?.use
  return (use?.browserName ?? use?.defaultBrowserType) === 'webkit'
}

/** The verdict on `test` once the run is over; `affected` is whether this machine runs the tier-up bug. */
export function retryVerdict(test: Pick<TestCase, 'outcome' | 'results' | 'parent'>, affected = webkitWasmAffected): RetryVerdict {
  const outcome = test.outcome()
  if (outcome === 'expected' || outcome === 'skipped') return 'passed'
  if (outcome !== 'flaky' || !affected || !inWebKit(test)) return 'red'
  const retried = test.results.filter(result => result.status !== 'passed' && result.status !== 'skipped')
  return retried.length > 0 && retried.every(result => result.status === 'failed') ? 'flaky-passed' : 'red'
}

/** What the reporter writes, where; a test passes its own. */
export interface WebKitWasmOptions {
  /** Whether this machine runs the tier-up bug; by default, whether it is darwin on arm64. */
  affected?: boolean
  /** The job summary file to append the accepted retries to; by default `GITHUB_STEP_SUMMARY`, when set. */
  summaryPath?: string
  log?: (line: string) => void
}

/** A test's title and the first error of the attempt that decided its verdict, indented under it. */
function listing(test: Pick<TestCase, 'titlePath'>, attempt: TestResult | undefined): string {
  const error = (attempt?.errors[0]?.message ?? attempt?.status ?? 'unknown')
    // eslint-disable-next-line no-control-regex -- Playwright colors its messages; a job summary shows the codes as text.
    .replaceAll(/\u001b\[[0-9;]*m/gu, '')
    .trimEnd()
    .replaceAll('\n', '\n    ')
  return `${test.titlePath().filter(Boolean).join(' › ')}: ${error}`
}

/**
 * Lists every test `retryVerdict` accepts as `flaky-passed` (on the console and in the job summary) and fails the run
 * for any other test that needed a retry.
 */
export default class WebKitWasmReporter implements Reporter {
  private suite: Suite | undefined
  private readonly affected: boolean
  private readonly summaryPath: string | undefined
  private readonly log: (line: string) => void

  constructor(options: WebKitWasmOptions = {}) {
    this.affected = options.affected ?? webkitWasmAffected
    this.summaryPath = options.summaryPath ?? process.env.GITHUB_STEP_SUMMARY
    this.log = options.log ?? (line => console.error(line))
  }

  onBegin(_config: unknown, suite: Suite): void {
    this.suite = suite
  }

  // eslint-disable-next-line @typescript-eslint/require-await -- Reporter.onEnd overrides the status through a promise.
  async onEnd(result: FullResult): Promise<{status?: FullResult['status']} | undefined> {
    const accepted: string[] = []
    const rejected: string[] = []
    for (const test of this.suite?.allTests() ?? []) {
      if (test.outcome() !== 'flaky') continue
      const attempt = test.results.find(run => run.status !== 'passed' && run.status !== 'skipped')
      ;(retryVerdict(test, this.affected) === 'flaky-passed' ? accepted : rejected).push(listing(test, attempt))
    }
    if (accepted.length) {
      this.log(
        `Passed on a retry, which WebKit gets on Apple silicon for its Wasm tier-up bug:\n${accepted.map(line => `  ${line}`).join('\n')}`,
      )
      if (this.summaryPath) {
        appendFileSync(
          this.summaryPath,
          `### Retries for WebKit's Wasm tier-up bug\n\nThese tests failed and then passed on their retry (githubnext/projections#453):\n\n\`\`\`text\n${accepted.join('\n')}\n\`\`\`\n\n`,
        )
      }
    }
    if (!rejected.length) return undefined
    this.log(
      `These tests passed only on a retry, which they get for nothing but WebKit's Wasm tier-up bug (a failure, not a timeout, in WebKit on Apple silicon):\n${rejected.map(line => `  ${line}`).join('\n')}`,
    )
    return result.status === 'passed' ? {status: 'failed'} : undefined
  }
}
