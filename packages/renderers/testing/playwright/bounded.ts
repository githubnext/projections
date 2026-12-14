// A bound on each request a test makes of the stage page, kept in the test process.
import type {StageState} from '../src/types.js'

const noop = () => undefined

/**
 * How long one stage request may take before it fails, ms. The stage's own waits are bounded in the page (a frame's
 * arrival at its height at 60 s, a probe measurement at 10 s) and a heavy scenario loads in under 15 s on a slow
 * runner, so a request still unanswered after this is stuck: a renderer that never acknowledged a paint (`seek` waits
 * for it with no bound of its own), or a page that no longer runs. The bound is in the test process because the page's
 * own timers can't fire in the second case: WebKit runs the sandboxed renderer frame in the host page's process,
 * so a renderer stuck in its document, or a web process exhausted by the frames WebKit keeps (`framesPerStagePage`),
 * stops the host's event loop with it.
 */
export const stageRequestTimeoutMs = 90_000

/** What the test last heard from the stage, for a request that goes unanswered. */
export class StageRecord {
  scenario: string | undefined
  state: StageState | undefined
  answered: string | undefined
  at = Date.now()

  /** Notes a request's answer: a state it returned, and that the page still answered then. */
  heard(what: string, value: unknown): void {
    this.answered = what
    this.at = Date.now()
    if (isState(value)) this.state = value
  }

  /** The stage's last known state, in a line. */
  describe(): string {
    const state = this.state
    const shown = state
      ? `status ${state.status}${state.bundle ? `, renderer ${state.bundle}` : ''}${state.comparisonMode ? `, ${state.comparisonMode}` : ''}, progress ${state.progress}, painted ${state.rendered ?? 'nothing'}${state.height === undefined ? '' : `, asked for ${state.height}px`}${state.errors.length ? `, errors: ${state.errors.join('; ')}` : ''}`
      : 'no state yet'
    const last = this.answered ? `; it last answered ${this.answered} ${((Date.now() - this.at) / 1000).toFixed(1)} s before` : ''
    return `${shown}${last}`
  }
}

/** What `bounded`'s timer settles with: the request timed out, and fails whatever it does after. */
const timedOut = Symbol('timed out')

/** How long each question `stageLiveness` asks may go unanswered, ms. */
export const livenessTimeoutMs = 5_000

/** What `stageLiveness` asks of the page: its stage's progress and paint after an animation frame, and its renderer's. */
export interface LivenessPage {
  evaluate: <R>(run: () => R | Promise<R>) => Promise<R>
  frameLocator: (selector: string) => {locator: (selector: string) => {evaluate: <R>(run: (root: Element) => R | Promise<R>) => Promise<R>}}
}

/** `run`'s answer, or `undefined` when it gives none within `timeoutMs`; a failure as its message. */
async function within<T>(run: () => Promise<T>, timeoutMs: number): Promise<{value: T} | {error: string} | undefined> {
  let timer: ReturnType<typeof setTimeout> | undefined
  const silent = new Promise<undefined>(resolve => {
    timer = setTimeout(() => resolve(undefined), timeoutMs)
  })
  try {
    return await Promise.race([run().then(value => ({value})), silent])
  } catch (error) {
    return {error: error instanceof Error ? error.message : String(error)}
  } finally {
    clearTimeout(timer)
  }
}

/**
 * What the stage page whose request went unanswered is doing now, in words: whether the host page runs an animation
 * frame and what its renderer last acknowledged, and whether the renderer's frame runs one and what progress it shows
 * (its `[data-progress]`). A page and frame that both paint, the frame at an earlier progress, never applied the
 * progress asked for; neither painting is a web process that stopped running (WebKit runs the frame in the page's).
 * Each question has `timeoutMs` to be answered.
 */
export async function stageLiveness(page: LivenessPage, timeoutMs = livenessTimeoutMs): Promise<string> {
  const host = await within(
    () =>
      page.evaluate(
        () =>
          new Promise<{progress: number; rendered: number | undefined}>(resolve => {
            requestAnimationFrame(() => {
              const state = globalThis.projectionsStage.state()
              resolve({progress: state.progress, rendered: state.rendered})
            })
          }),
      ),
    timeoutMs,
  )
  const frame = await within(
    () =>
      page
        .frameLocator('#stage-frame iframe')
        .locator(':root')
        .evaluate(
          root =>
            new Promise<string | null>(resolve => {
              requestAnimationFrame(() => {
                resolve(root.querySelector('[data-progress]')?.getAttribute('data-progress') ?? null)
              })
            }),
        ),
    timeoutMs,
  )
  const said = <T>(who: string, answer: Awaited<ReturnType<typeof within<T>>>, paints: (value: T) => string) => {
    if (!answer) return `${who} ran no animation frame within ${timeoutMs / 1000} s`
    if ('error' in answer) return `${who} couldn't be asked (${answer.error})`
    return `${who} paints, ${paints(answer.value)}`
  }
  const hostSays = said(
    'the stage page',
    host,
    value => `at progress ${value.progress}, its renderer having acknowledged ${value.rendered ?? 'nothing'}`,
  )
  const frameSays = said("its renderer's frame", frame, value => `showing ${value === null ? 'no progress' : `progress ${value}`}`)
  return `${hostSays}; ${frameSays}`
}

function isState(value: unknown): value is StageState {
  return typeof value === 'object' && value !== null && 'status' in value && 'progress' in value && 'errors' in value
}

/**
 * Resolves with `request`, or fails after `stageRequestTimeoutMs` naming it, the scenario and the stage's last known
 * state, and what `inspect` (`stageLiveness`) finds the page and its renderer frame doing now, which tells a renderer
 * that never acknowledged its paint from a page that stopped running. A request left unanswered is rejected once
 * Playwright closes the page; that rejection is ignored.
 */
export async function bounded<T>(
  record: StageRecord,
  what: string,
  request: Promise<T>,
  timeoutMs = stageRequestTimeoutMs,
  inspect?: () => Promise<string>,
): Promise<T> {
  let timer: ReturnType<typeof setTimeout> | undefined
  const expired = new Promise<typeof timedOut>(resolve => {
    timer = setTimeout(() => resolve(timedOut), timeoutMs)
  })
  try {
    const value = await Promise.race([request, expired])
    if (value !== timedOut) {
      record.heard(what, value)
      return value
    }
  } finally {
    clearTimeout(timer)
  }
  // Timed out, whatever the request does from now on: it fails, after asking the page what it is doing.
  request.catch(noop)
  const scenario = record.scenario ? ` for ${record.scenario}` : ''
  const message = `The stage page didn't answer ${what}${scenario} within ${timeoutMs / 1000} s: a renderer that never acknowledged its paint, or a page (with the renderer frame in its process) that stopped running. Last known: ${record.describe()}.`
  if (!inspect) throw new Error(message)
  let found: string
  try {
    found = `Now: ${await inspect()}.`
  } catch (error) {
    found = `Asking the page what it is doing failed: ${String(error)}.`
  }
  throw new Error(`${message} ${found}`)
}
