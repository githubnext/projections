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

/** The sign that marks an item a list gained or lost (`ListChangeMark`, a text `MemberChange`), one character each. */
export const listSigns = {added: '+', removed: '−'} as const

/** One item of a list as `listChange` reads it: unmarked when both lists have it, else the side that alone does. */
export interface ListItem {
  /** The item as written (`formatValue`), or as JSON, with every other item, when two items of the lists would read the same. */
  text: string
  /** `added` in the After list when the Before one has fewer of it, `removed` in the Before list the other way round. */
  change?: 'added' | 'removed'
}

/** Two revisions of a list, each whole and in its own order, with the items only one of them has marked (`listChange`). */
export interface ListChange {
  /** The Before list, in its order, an item the After one has fewer of marked `removed`. */
  before: ListItem[]
  /** The After list, in its order, an item the Before one has fewer of marked `added`. */
  after: ListItem[]
}

/**
 * A list's change read as the list: both revisions whole, in their own order, the items both keep unmarked and only
 * those one side has more of marked, `removed` in Before and `added` in After, counting repeats. So `[sort_path]` to
 * `[sort_path, id]` reads `(sort_path) → (sort_path, +id)`: the list gained `id`, and nothing it kept reads as changed,
 * where its members alone (`listMembers`) would leave `id` without the list it joined. A list whose items only moved has
 * none marked; the two orders say how. Undefined unless both are lists of strings, numbers or booleans.
 */
export function listChange(before: unknown, after: unknown): ListChange | undefined {
  if (!Array.isArray(before) || !Array.isArray(after) || !before.every(isScalar) || !after.every(isScalar)) return undefined
  const key = (value: Scalar) => JSON.stringify(value)
  // Items that would read alike though they differ (`1` and `"1"`): then every item of both lists is written as JSON,
  // as `formatChange` writes a change between such values, so no two differing items read alike, a quoted string's
  // JSON included, and a reorder or a swap between them still shows.
  const readings = new Map<string, Set<string>>()
  for (const value of [...before, ...after]) {
    const text = formatValue(value)
    readings.set(text, (readings.get(text) ?? new Set()).add(key(value)))
  }
  const collides = [...readings.values()].some(values => values.size > 1)
  const written = (value: Scalar) => (collides ? key(value) : formatValue(value))
  const mark = (from: readonly Scalar[], other: readonly Scalar[], change: 'added' | 'removed'): ListItem[] => {
    const left = new Map<string, number>()
    for (const value of other) left.set(key(value), (left.get(key(value)) ?? 0) + 1)
    return from.map(value => {
      const count = left.get(key(value)) ?? 0
      if (!count) return {text: written(value), change}
      left.set(key(value), count - 1)
      return {text: written(value)}
    })
  }
  return {before: mark(before, after, 'removed'), after: mark(after, before, 'added')}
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
