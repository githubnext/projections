// Shared by the CLI's browser specs: values they expect to be there, and JSON they read, checked where they read it, so
// a failing spec says what was missing instead of failing on `undefined` further on.
import type {ChildProcess} from 'node:child_process'

/** `value`, when it is there; else an error naming `what`. */
export function required<T>(value: T | null | undefined, what: string): T {
  if (value === null || value === undefined) throw new Error(`${what} is missing`)
  return value
}

/** The CLI under test, which playwright.config.ts names. */
export const cliPath = () => required(process.env.PROJECTIONS_CLI, 'PROJECTIONS_CLI (the CLI under test)')

/**
 * Stops `child` and waits for it to exit; at once when it has already (or was never started). A viewer stopped by a
 * signal shuts down gracefully, for up to seconds while its open pages' requests finish, and writes to its cache
 * meanwhile (it removes its record, and work in flight finishes), so a spec removes that directory only after this:
 * removed sooner, it can fail with ENOTEMPTY. Windows has no such signal (`kill` terminates the process), but keeps a
 * running process's directory in use.
 */
export async function stop(child?: ChildProcess): Promise<void> {
  if (child?.exitCode !== null || child.signalCode !== null) return
  const exited = new Promise(resolve => {
    child.once('exit', resolve)
  })
  child.kill()
  await exited
}

/** A JSON object, its fields still unchecked. */
export const isRecord = (value: unknown): value is Record<string, unknown> =>
  typeof value === 'object' && value !== null && !Array.isArray(value)

/**
 * `value` checked by `guard`; an error naming `what` when it isn't what the spec reads. The error doesn't quote `value`:
 * a reply can hold a viewer's token-bearing URLs, which would land in CI's logs.
 */
export function checked<T>(value: unknown, guard: (value: unknown) => value is T, what: string): T {
  if (!guard(value)) throw new Error(`${what} isn't what this spec reads`)
  return value
}
