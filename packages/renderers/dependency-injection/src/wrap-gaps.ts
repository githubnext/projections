// The room a wrapped layer's arrows need: lanes down the gaps between its columns, and tracks in the gaps between rows.
import {corridorWidth, trackSpacing, wrapAcross} from '@githubnext/projections-renderer-kit'
import {diMetrics} from './geometry.js'
import type {DiPosition} from './layout.js'

/**
 * Where an arrow from a wrapped layer's card runs down past the rows below it, as the kit's router picks one
 * (`routeBoxEdge`): of the gaps between its layer's columns that no card in a row between it and its target's row
 * blocks, the nearest the way to its target, then the nearest its card. Undefined when no card between is in the
 * way down to its target (it turns once, in the gap below its card), or it leaves an unwrapped layer.
 */
function corridorOf(from: DiPosition, to: DiPosition, step: number, positions: Iterable<DiPosition>): number | undefined {
  const between = from.wrapped ? [...positions].filter(other => other.depth > from.depth && other.depth < to.depth) : []
  const clear = (diMetrics.width + corridorWidth(1)) / 2
  // Straight down to its target, where no card between is in the way.
  if (!between.some(other => Math.abs(other.x - to.x) < clear)) return undefined
  const cost = (x: number) => Math.abs(x - from.x) + Math.abs(x - to.x) + Math.abs(x - from.x) / step / 1000
  return Array.from({length: 2 * (wrapAcross + 1)}, (_, index) => from.x + (index % 2 ? 1 : -1) * (Math.floor(index / 2) + 0.5) * step)
    .filter(x => !between.some(other => Math.abs(other.x - x) < clear))
    .toSorted((a, b) => cost(a) - cost(b))[0]
}

/**
 * The column gap a wrapped layer needs: as wide as its busiest gap between columns needs for the runs down it (the
 * kit's `corridorWidth`, one run for each card that sends arrows down it), at least `diMetrics.columnGap`.
 */
export function wrappedGap(
  rows: readonly (readonly string[])[],
  positions: ReadonlyMap<string, DiPosition>,
  children: ReadonlyMap<string, readonly string[]>,
): number {
  const runs = new Map<number, Set<string>>()
  const step = diMetrics.width + diMetrics.columnGap
  for (const id of rows.flat()) {
    const from = positions.get(id)
    for (const child of children.get(id) ?? []) {
      const to = positions.get(child)
      const corridor = from && to && corridorOf(from, to, step, positions.values())
      if (corridor !== undefined) runs.set(Math.round(corridor), (runs.get(Math.round(corridor)) ?? new Set()).add(id))
    }
  }
  return Math.max(diMetrics.columnGap, ...[...runs.values()].map(cards => corridorWidth(cards.size)))
}

/**
 * How much taller each gap between rows grows (by the row above it), so the gaps arrows from a wrapped layer turn in
 * hold every run that shares one on a track of its own (the kit's `routeTracks`): `trackSpacing` for each run past the
 * three a row gap holds (`diMetrics.rowGap`). An arrow turns once in the gap below its card, from where it leaves to
 * where it arrives, or, past cards in the rows between (`corridorOf`), into the corridor in the gap below its card and
 * out of it in the gap above its target. Runs overlapping across are counted together, a card's runs one way as one (a
 * trunk).
 */
export function rowGapGrowth(
  positions: ReadonlyMap<string, DiPosition>,
  children: ReadonlyMap<string, readonly string[]>,
  stepOf: ReadonlyMap<string, number>,
): number[] {
  const turns = new Map<number, {low: number; high: number; bundle: string; wrapped: boolean}[]>()
  const turn = (gap: number, a: number, b: number, bundle: string, wrapped: boolean) => {
    turns.set(gap, [...(turns.get(gap) ?? []), {low: Math.min(a, b), high: Math.max(a, b), bundle, wrapped}])
  }
  for (const [id, list] of children) {
    const from = positions.get(id)
    for (const child of list) {
      const to = positions.get(child)
      if (!from || !to) continue
      const corridor = corridorOf(from, to, stepOf.get(id) ?? diMetrics.width + diMetrics.columnGap, positions.values())
      if (corridor === undefined) turn(from.depth, from.x, to.x, `${id}\u0000${Math.sign(to.x - from.x)}`, from.wrapped)
      else {
        turn(from.depth, from.x, corridor, `${id}\u0000${corridor}`, true)
        turn(to.depth - 1, corridor, to.x, `${id}\u0000${corridor}`, true)
      }
    }
  }
  const extra: number[] = []
  for (const [gap, list] of turns) {
    if (!list.some(item => item.wrapped)) continue
    // Runs overlapping across, joined into groups, each counted by its bundles.
    interface Item {
      low: number
      high: number
      bundle: string
      up?: Item
    }
    const items: Item[] = list.map(item => ({...item}))
    const root = (item: Item): Item => (item.up ? (item.up = root(item.up)) : item)
    for (const [at, p] of items.entries()) {
      for (const q of items.slice(at + 1)) {
        const [a, b] = [root(p), root(q)]
        if (a !== b && Math.min(p.high, q.high) - Math.max(p.low, q.low) > 2) a.up = b
      }
    }
    const groups = new Map<Item, Set<string>>()
    for (const item of items) groups.set(root(item), (groups.get(root(item)) ?? new Set()).add(item.bundle))
    extra[gap] = Math.max(0, Math.max(...[...groups.values()].map(group => group.size)) - 3) * trackSpacing
  }
  return Array.from({length: Math.max(0, ...[...positions.values()].map(position => position.depth + 1))}, (_, gap) => extra[gap] ?? 0)
}
