// A listing card's service part partway through a scope switch's move, where the two layouts split the card
// differently: a collection line only one of them draws.
import type {DiDiffUnit, ScopeSplit} from './diff-model.js'

const mixed = (a: number, b: number, mix: number) => a + (b - a) * mix

/**
 * A listing card's service part `mix` of the way between the two layouts (`DiDiffUnit.scopeSplit`), where they differ:
 * where it ends, and the collection line one of them draws, fading in or out with the move. Undefined where they match.
 */
export function splitBetween(old: DiDiffUnit, now: DiDiffUnit, mix: number): ScopeSplit | undefined {
  const [was, is] = [old.listing?.layout, now.listing?.layout]
  if (!was || !is || (was.split === is.split && !was.collection === !is.collection)) return undefined
  const split = mixed(was.split, is.split, mix)
  if (is.collection) return {split, collection: {lines: is.collection, presence: was.collection ? 1 : mix}}
  if (was.collection) return {split, collection: {lines: was.collection, presence: 1 - mix}}
  return {split}
}
