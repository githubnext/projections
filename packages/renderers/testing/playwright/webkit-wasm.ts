import type {FullResult, Reporter, Suite, TestCase, TestResult} from '@playwright/test/reporter'

/**
 * Playwright's WebKit on Apple silicon sometimes runs a WebAssembly function's new BBQ or OMG tier while JavaScriptCore
 * is still publishing it: a crash report shows a Worker executing zeroed code at the new entrypoint while a Wasm
 * compiler thread is in `CalleeGroup::installOptimizedCallee`, synchronizing the other threads' instruction streams.
 * The web process dies of `SIGILL`, or a module traps where its code can't (out of bounds memory, a `call_indirect`
 * signature mismatch, `unreachable`). The modules are not at fault: x86 orders instruction fetches itself, so CI's Linux
 * WebKit never does it, and WebKit replaced that publication on 2026-12-01 (WebKit/WebKit@afd0f3c4431e, "Publish Wasm
 * tiers through patchable entry gates without cross-thread instruction-cache barriers"), after the latest WebKit build
 * Playwright has released. Each page that loads a scenario compiles the engine, the default comparator and the rules
 * interpreter and tiers them up again, so a run of hundreds of tests meets it now and then.
 *
 * Until Playwright ships that WebKit, WebKit projects there retry a failed test once (`webkitWasmRetries`), and the
 * reporter this module exports by default fails the run when a test passed only on its retry after failing any other
 * way, so a retry hides nothing but this crash. Remove both once Playwright's WebKit includes the fix.
 */
export const webkitWasmAffected = process.platform === 'darwin' && process.arch === 'arm64'

/** Retries for a WebKit project: one where its Wasm tier-up can crash, none elsewhere. */
export const webkitWasmRetries = webkitWasmAffected ? 1 : 0

/**
 * What a test reports when the crash meets it: the web process (and so the page) gone, or a module trap or engine
 * failure where the code can't trap. A test timeout is never one: a hang is a different problem (githubnext/projections#151).
 */
const symptoms = /Target page, context or browser has been closed|Target crashed|comparator trapped: |Wasm engine execution failed/u

/** Whether a failed attempt is explained by the WebKit Wasm crash: it failed (not timed out), and every error is a symptom. */
export function webkitWasmFailure(result: Pick<TestResult, 'status' | 'errors'>): boolean {
  return (
    result.status === 'failed' &&
    result.errors.length > 0 &&
    result.errors.every(error => symptoms.test(`${error.message ?? ''}\n${error.stack ?? ''}`))
  )
}

/**
 * Fails the run when a test passed only on a retry after an attempt that `webkitWasmFailure` doesn't explain, naming
 * the test and that attempt's first error. A test that fails every attempt fails the run already.
 */
export default class WebKitWasmReporter implements Reporter {
  private suite: Suite | undefined
  private readonly log: (line: string) => void

  constructor(options: {log?: (line: string) => void} = {}) {
    this.log = options.log ?? (line => console.error(line))
  }

  onBegin(_config: unknown, suite: Suite): void {
    this.suite = suite
  }

  // eslint-disable-next-line @typescript-eslint/require-await -- Reporter.onEnd overrides the status through a promise.
  async onEnd(result: FullResult): Promise<{status?: FullResult['status']} | undefined> {
    const unexplained = (this.suite?.allTests() ?? []).flatMap((test: TestCase) => {
      if (test.outcome() !== 'flaky') return []
      const attempt = test.results.find(run => run.status !== 'passed' && run.status !== 'skipped' && !webkitWasmFailure(run))
      if (!attempt) return []
      const error = attempt.errors[0]?.message?.split('\n')[0] ?? attempt.status
      return [`${test.titlePath().filter(Boolean).join(' › ')}: ${error}`]
    })
    if (!unexplained.length) return undefined
    this.log(
      `These tests passed only on a retry, which WebKit gets on Apple silicon only for its Wasm tier-up crash, after failing another way:\n${unexplained.map(line => `  ${line}`).join('\n')}`,
    )
    return result.status === 'passed' ? {status: 'failed'} : undefined
  }
}
