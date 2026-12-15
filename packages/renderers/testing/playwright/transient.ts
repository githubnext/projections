import type {Request} from '@playwright/test'
import {transientNetworkErrors} from '../src/constants.js'

/** The page events `retryingTransient` follows. */
export interface TransientPage {
  on: (event: 'requestfailed', listener: (request: Request) => void) => unknown
  off: (event: 'requestfailed', listener: (request: Request) => void) => unknown
}

/** A request of the page that failed with a transient network error, or an error that names one, in a line. */
export type TransientFailure = string

/** How `retryingTransient` tells a transient failure and a failed attempt, and where it says it retried. */
export interface TransientOptions<T> {
  /** Whether a network error (`net::ERR_…`) is transient; by default, whether it is one of `transientNetworkErrors`. */
  isTransient?: (errorText: string) => boolean
  /** Whether an attempt that resolved with `value` failed all the same, as checks that report a frame's failure do. */
  failed?: (value: T) => boolean
  /** Told each retry: what was retried and the failures that made it one. */
  retried?: (what: string, failures: readonly TransientFailure[]) => void
}

const isTransientNetworkError = (errorText: string) => transientNetworkErrors.includes(errorText)

/** The network errors Chromium names in a message, such as Playwright's `page.goto: net::ERR_… at <url>`. */
const networkErrors = (message: string) => message.match(/net::ERR_[A-Z_]+/gu) ?? []

/** What `recording` found: the attempt's value or error, and the transient failures met meanwhile. */
type Recorded<T> = ({value: T} | {error: unknown}) & {failures: TransientFailure[]}

/** Runs `run`, recording the requests of `page` that fail with a transient network error meanwhile. */
async function recording<T>(page: TransientPage, isTransient: (errorText: string) => boolean, run: () => Promise<T>): Promise<Recorded<T>> {
  const failures: TransientFailure[] = []
  const failed = (request: Request) => {
    const errorText = request.failure()?.errorText
    if (errorText !== undefined && isTransient(errorText)) failures.push(`${request.url()}: ${errorText}`)
  }
  page.on('requestfailed', failed)
  try {
    return {value: await run(), failures}
  } catch (error) {
    const message = error instanceof Error ? error.message : String(error)
    if (!failures.length && networkErrors(message).some(isTransient)) failures.push(message.split('\n', 1)[0] ?? message)
    return {error, failures}
  } finally {
    page.off('requestfailed', failed)
  }
}

/**
 * Runs `attempt` once more, in a fresh stage (`attempt(true)`), when it failed (threw, or resolved with a value `failed`
 * says failed) after a request of `page` met a transient network error (`transientNetworkErrors`). A stage page or
 * renderer document that never arrived can't say it is ready, so its stage fails at its ready timeout, however long
 * that is: it was never the renderer's to meet. Any other failure, and a second one, is the test's.
 */
export async function retryingTransient<T>(
  page: TransientPage,
  what: string,
  attempt: (fresh: boolean) => Promise<T>,
  {isTransient = isTransientNetworkError, failed, retried}: TransientOptions<T> = {},
): Promise<T> {
  const first = await recording(page, isTransient, () => attempt(false))
  const succeeded = 'value' in first && !failed?.(first.value)
  if (succeeded || !first.failures.length) {
    if ('value' in first) return first.value
    throw first.error
  }
  retried?.(what, first.failures)
  return attempt(true)
}
