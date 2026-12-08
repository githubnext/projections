// How a field's extracted values are written for drawing: as text, and a list's change as the members it gained and lost.

/** The members a list gained and lost (see `listMembers`), each as written (`formatValue`), in list order. */
export interface ListMembers {
  /** Members the After list has more of than the Before one. */
  added: readonly string[]
  /** Members the Before list has more of than the After one. */
  removed: readonly string[]
}

type Scalar = string | number | boolean | null
const isScalar = (value: unknown): value is Scalar =>
  value === null || typeof value === 'string' || typeof value === 'number' || typeof value === 'boolean'

/**
 * What a list of strings, numbers or booleans gained and lost between two revisions, counting repeats: `['a', 'b']`
 * to `['a', 'c', 'b']` added `c`. Undefined unless both are such lists, when the members both keep changed order (or
 * only the order changed), and when a member gained reads the same as one lost.
 */
export function listMembers(before: unknown, after: unknown): ListMembers | undefined {
  if (!Array.isArray(before) || !Array.isArray(after) || !before.every(isScalar) || !after.every(isScalar)) return undefined
  const key = (value: Scalar) => JSON.stringify(value)
  // Each list's members the other has as many of (`kept`), in order, and the rest (`extra`).
  const split = (from: readonly Scalar[], other: readonly Scalar[]) => {
    const left = new Map<string, number>()
    for (const value of other) left.set(key(value), (left.get(key(value)) ?? 0) + 1)
    const kept: string[] = [],
      extra: string[] = []
    for (const value of from) {
      const count = left.get(key(value)) ?? 0
      if (count) {
        left.set(key(value), count - 1)
        kept.push(key(value))
      } else extra.push(formatValue(value))
    }
    return {kept, extra}
  }
  const was = split(before, after),
    now = split(after, before)
  // Members both keep in another order: the order changed too, which members alone wouldn't say.
  if (was.kept.join('\u0000') !== now.kept.join('\u0000')) return undefined
  // Members that read alike (`"1"` and `1`) would hide the change: the lists show whole instead.
  const lost = new Set(was.extra)
  if (now.extra.some(member => lost.has(member))) return undefined
  return now.extra.length || was.extra.length ? {added: now.extra, removed: was.extra} : undefined
}

/**
 * A change's two values as `formatValue` writes them, as JSON both when that would write different values alike
 * (`false` and `"false"`, `1` and `"1"`), so the line still shows the change.
 */
export function formatChange(before: unknown, after: unknown): {before: string; after: string} {
  const [was, now] = [formatValue(before), formatValue(after)]
  if (was !== now) return {before: was, after: now}
  const json = (value: unknown, written: string) => (value === undefined ? written : JSON.stringify(value))
  return {before: json(before, was), after: json(after, now)}
}

/** An extracted value as it is written: strings as they are, everything else as JSON, and an absent value as `null`. */
export function formatValue(value: unknown): string {
  if (value === undefined || value === null) return 'null'
  return typeof value === 'string' ? value : JSON.stringify(value)
}
