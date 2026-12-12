// Shared by the CLI's browser specs: values they expect to be there, and JSON they read, checked where they read it, so
// a failing spec says what was missing instead of failing on `undefined` further on.

/** `value`, when it is there; else an error naming `what`. */
export function required<T>(value: T | null | undefined, what: string): T {
  if (value === null || value === undefined) throw new Error(`${what} is missing`)
  return value
}

/** The CLI under test, which playwright.config.ts names. */
export const cliPath = () => required(process.env.PROJECTIONS_CLI, 'PROJECTIONS_CLI (the CLI under test)')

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
