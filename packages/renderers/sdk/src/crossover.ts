// Where every crossfade between two revisions turns from a row's before side to its after side. A primitive the SDK uses
// itself (its frames, statistics and quantities) and the kit builds on (`current`, `present`), so it lives here. It is
// internal: the `/crossover` entry isn't part of `@githubnext/projections-sdk`, which re-exports other entries only.
import {crossover} from './constants.js'

/** A row's two sides, either of which may be missing. */
interface Sides<T> {
  before?: T | undefined
  after?: T | undefined
}

/** Whether a crossfade at this local progress shows its after side: from `crossover` on. */
export const showsAfter = (progress: number): boolean => progress >= crossover

/**
 * The side of a row a viewer reads at this point: before until the crossover, then after. A row on one side only gives
 * that side throughout, and a row on neither gives nothing.
 */
export function crossfaded<T>(sides: Sides<T>, progress: number): T | undefined {
  return showsAfter(progress) ? (sides.after ?? sides.before) : (sides.before ?? sides.after)
}

/**
 * Which side of a row a viewer reads at this point, as `crossfaded` does: a row on both sides turns at the crossover,
 * and one on a single side shows that side throughout.
 */
export function shownSide(sides: Sides<unknown>, progress: number): 'before' | 'after' {
  if (sides.before !== undefined && sides.after !== undefined) return showsAfter(progress) ? 'after' : 'before'
  return sides.after === undefined ? 'before' : 'after'
}
