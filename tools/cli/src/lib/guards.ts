// Checking what comes from outside the program (JSON files, command output, imported modules) before using it as a
// type, and values the code expects to be there, with an error that says what was missing. It imports nothing: the CI
// planner's modules use it, and `ci replay` loads them from an archive outside the checkout, where no package resolves.
import {jsonPreviewLength} from '../constants.ts'

/** A check that a value is a `T`. */
export type Guard<T> = (value: unknown) => value is T

/** A field `shape` accepts missing (or `undefined`), else checked by its guard. */
export interface Optional<T> {
  readonly optional: Guard<T>
}

/** Marks a `shape` field as one a value may leave out. */
export const optional = <T>(guard: Guard<T>): Optional<T> => ({optional: guard})

type Fields = Record<string, Guard<unknown> | Optional<unknown>>
type Checked<F> = F extends Guard<infer T> ? T : F extends Optional<infer T> ? T : never

/** The type a `shape` of `F` checks for: its required fields, and its optional ones as optional properties. */
export type Shape<F extends Fields> = {
  -readonly [K in keyof F as F[K] extends Optional<unknown> ? never : K]: Checked<F[K]>
} & {
  -readonly [K in keyof F as F[K] extends Optional<unknown> ? K : never]?: Checked<F[K]>
}

export const isString = (value: unknown): value is string => typeof value === 'string'
export const isNumber = (value: unknown): value is number => typeof value === 'number'
export const isBoolean = (value: unknown): value is boolean => typeof value === 'boolean'

/** A JSON object (not an array or `null`), whose fields are still unchecked. */
export function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value)
}

/** An array whose every item passes `item`. */
export const arrayOf =
  <T>(item: Guard<T>): Guard<T[]> =>
  (value): value is T[] =>
    Array.isArray(value) && value.every(entry => item(entry))

/** An object whose every value passes `item`, such as a manifest's `scripts`. */
export const recordOf =
  <T>(item: Guard<T>): Guard<Record<string, T>> =>
  (value): value is Record<string, T> =>
    isRecord(value) && Object.values(value).every(entry => item(entry))

/** One of these values, such as a status. */
export const oneOf =
  <const V extends readonly (string | number | boolean)[]>(...values: V): Guard<V[number]> =>
  (value): value is V[number] =>
    values.some(item => item === value)

/** Either of two checks. */
export const either =
  <A, B>(first: Guard<A>, second: Guard<B>): Guard<A | B> =>
  (value): value is A | B =>
    first(value) || second(value)

/**
 * An object with these fields, each passing its guard (or missing, for an `optional` one). Other fields are allowed
 * and left unchecked, so a guard names only what its reader uses.
 */
export function shape<F extends Fields>(fields: F): Guard<Shape<F>> {
  return (value): value is Shape<F> =>
    isRecord(value) &&
    Object.entries(fields).every(([key, check]) => {
      const field = value[key]
      return typeof check === 'function' ? check(field) : field === undefined || check.optional(field)
    })
}

/**
 * `text` parsed as JSON, unchecked. Invalid JSON is an error naming `what` and the line and column where it breaks,
 * when the engine gives them; the native message, which may quote the input, stays in its `cause`.
 */
export function parseJsonValue(text: string, what: string): unknown {
  try {
    const value: unknown = JSON.parse(text)
    return value
  } catch (error) {
    const location = error instanceof SyntaxError ? / \(line \d+ column \d+\)$/u.exec(error.message)?.[0] : undefined
    throw new SyntaxError(`${what} contains invalid JSON${location ?? ''}`, {cause: error})
  }
}

/** `text` parsed as JSON and checked by `guard`; `what` names it in the error when it isn't what the guard expects. */
export function parseJson<T>(text: string, guard: Guard<T>, what: string): T {
  const parsed = parseJsonValue(text, what)
  if (!guard(parsed)) throw new Error(`${what} isn't the JSON expected: ${preview(text)}`)
  return parsed
}

/** The start of `text`, on one line, for an error message. */
function preview(text: string): string {
  const line = text.replaceAll(/\s+/gu, ' ').trim()
  return line.length > jsonPreviewLength ? `${line.slice(0, jsonPreviewLength)}…` : line
}

/**
 * `value`, when it is there; else an error naming `what`. For a value the code has just put or found there, so a
 * missing one is a bug in it, reported where it happens instead of as a `TypeError` later.
 */
export function present<T>(value: T | undefined, what: string): T {
  if (value === undefined) throw new Error(`${what} is missing`)
  return value
}

/** The first capture group of each of `pattern`'s matches in `text`; a match where it took no part adds nothing. */
export function firstGroups(text: string, pattern: RegExp): string[] {
  return [...text.matchAll(pattern)].flatMap(match => match[1] ?? [])
}

/** The message of a thrown value: an `Error`'s, else the value as text. */
export function errorMessage(error: unknown): string {
  return error instanceof Error ? error.message : String(error)
}
