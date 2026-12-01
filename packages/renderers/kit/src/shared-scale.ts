// One scale and one order for a quantitative renderer's items across both revisions, so a held pane draws a value at
// the size, and in the place, the diff and the other pane draw it.

/** A comparison row as `sharedScale` and `sharedOrder` read it: its revisions' items. */
export interface ScaledRow<T> {
  /** The item in Before, if it has one. */
  before?: T | undefined
  /** The item in After, if it has one. */
  after?: T | undefined
}

/** A scale over both revisions (`sharedScale`). */
export interface SharedScale {
  /** The largest value either revision has; 0 when none is positive. */
  max: number
  /** A value as a fraction of `max`, 0 to 1 (0 when `max` is 0): a bar's length, a circle's area. */
  scale: (value: number) => number
}

/**
 * One scale for both revisions: `max` is the largest value `value(item)` gives in either, so a bar has one length in
 * the diff, in either held pane and at every progress. Mark each element sized by it with `scaleAttributes(name)`:
 * the endpoint checks then allow its size to differ from an unchanged comparison of one revision (which scales to
 * that revision alone) by one factor for the whole scale.
 */
export function sharedScale<T>(rows: Iterable<ScaledRow<T>>, value: (item: T) => number | undefined): SharedScale {
  let max = 0
  for (const row of rows) {
    for (const item of [row.before, row.after]) {
      if (item === undefined) continue
      const found = value(item)
      if (found !== undefined && Number.isFinite(found) && found > max) max = found
    }
  }
  return {max, scale: found => (max > 0 ? Math.max(0, Math.min(1, found / max)) : 0)}
}

/** The attribute that marks an element sized by a shared scale (`data-projections-scale`), named per scale. */
export function scaleAttributes(name: string): {'data-projections-scale': string} {
  return {'data-projections-scale': name}
}

/**
 * One order for both revisions: items ranked by the larger of their row's two values (`value(item)`), `descending`
 * (the default) or `ascending`, ties by ID, so an item keeps its place from Before to After and in either held pane.
 * Sort a revision's items, or the union's, with it. Mark the list it orders with `orderAttributes`: the endpoint
 * checks then accept its items in the union's order rather than one revision's.
 */
export function sharedOrder<T extends {id: string}>(
  rows: Iterable<ScaledRow<T>>,
  value: (item: T) => number | undefined,
  direction: 'ascending' | 'descending' = 'descending',
): (a: T, b: T) => number {
  const ranks = new Map<string, number>()
  for (const row of rows) {
    const values = [row.before, row.after].flatMap(item => (item === undefined ? [] : [value(item) ?? Number.NEGATIVE_INFINITY]))
    const rank = values.length ? Math.max(...values) : Number.NEGATIVE_INFINITY
    for (const item of [row.before, row.after]) if (item !== undefined) ranks.set(item.id, rank)
  }
  const sign = direction === 'descending' ? -1 : 1
  return (a, b) => {
    const [x, y] = [ranks.get(a.id) ?? Number.NEGATIVE_INFINITY, ranks.get(b.id) ?? Number.NEGATIVE_INFINITY]
    if (x !== y) return x === Number.NEGATIVE_INFINITY ? 1 : y === Number.NEGATIVE_INFINITY ? -1 : sign * (x - y)
    return a.id < b.id ? -1 : a.id > b.id ? 1 : 0
  }
}

/** The attribute that marks a list ordered by `sharedOrder` (`data-projections-order`). */
export const orderAttributes = {'data-projections-order': ''} as const
