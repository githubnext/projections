// A listing card's service part partway through a scope switch's move, where the two layouts split the card
// differently: a collection line only one of them draws.
import type {DiDiffUnit, ScopeSplit} from './diff-model.js'

const mixed = (a: number, b: number, mix: number) => a + (b - a) * mix

/** A listing card's service part as `unit` draws it: mid-move, as the move had it (`scopeSplit`); else at rest. */
function drawnSplit(unit: DiDiffUnit): ScopeSplit | undefined {
  if (unit.scopeSplit) return unit.scopeSplit
  const layout = unit.listing?.layout
  if (!layout) return undefined
  return {split: layout.split, ...(layout.collection ? {collection: {lines: layout.collection, presence: 1}} : {})}
}

/**
 * A listing card's service part `mix` of the way from how the old picture drew it (`old`, partway through a move a
 * switch back interrupts, say) to the new layout's (`DiDiffUnit.scopeSplit`), where they differ: where it ends, and the
 * collection line either draws, fading in or out with the move. Undefined where they match.
 */
export function splitBetween(old: DiDiffUnit, now: DiDiffUnit, mix: number): ScopeSplit | undefined {
  const [was, is] = [drawnSplit(old), now.listing?.layout]
  if (!was || !is) return undefined
  const presence = was.collection?.presence ?? 0
  if (was.split === is.split && presence === (is.collection ? 1 : 0)) return undefined
  const split = mixed(was.split, is.split, mix)
  if (is.collection) return {split, collection: {lines: is.collection, presence: mixed(presence, 1, mix)}}
  if (was.collection) return {split, collection: {lines: was.collection.lines, presence: presence * (1 - mix)}}
  return {split}
}
