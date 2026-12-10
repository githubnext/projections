// Progress through a presentation: clamping, easing, change emphasis, the phases of a step and which side a crossfade
// shows. `showsAfter` is a primitive the SDK uses itself (its frames and statistics), so it lives here; the kit builds
// `current` and `present` on it.
import {crossover} from '../constants.js'
import type {EntityChange} from './changes.js'
export {stepPhases} from '../constants.js'

/**
 * `value` clamped to the unit interval, 0 to 1: the normal form of every progress the presentation helpers take.
 *
 * @throws `RangeError` when `value` is `NaN` or infinite, so a bad progress fails loudly instead of drawing a blank.
 */
export function unit(value: number): number {
  if (!Number.isFinite(value)) throw new RangeError('Progress must be a finite number')
  return Math.max(0, Math.min(1, value))
}

function smooth(value: number): number {
  const t = unit(value)
  return t * t * (3 - 2 * t)
}

/**
 * The change emphasis hosts send as `highlighting` while a comparison plays: exactly 0 at both endpoints, easing up
 * over the first 10% of progress, 1 through the middle, and easing down over the last 10%, so endpoints show each
 * revision plainly. Progress is clamped to 0 to 1.
 *
 * @throws `RangeError` when `progress` isn't finite.
 */
export function diffEmphasis(progress: number): number {
  const t = unit(progress)
  return Math.min(smooth(t / 0.1), smooth((1 - t) / 0.1))
}

/** Progress through one phase of a step (see `stepPhases`), eased. */
export function phaseProgress(local: number, phase: readonly [number, number]): number {
  return smooth((unit(local) - phase[0]) / (phase[1] - phase[0]))
}

/** Whether a crossfade at this local progress shows its after side: from `crossover` on. */
export const showsAfter = (progress: number): boolean => progress >= crossover

/**
 * Which side of a row a viewer reads at this point, as the kit's `current` does: a row on both sides turns at the crossover, and
 * one on a single side shows that side throughout.
 */
export function shownSide(change: Pick<EntityChange<unknown>, 'before' | 'after'>, progress: number): 'before' | 'after' {
  if (change.before !== undefined && change.after !== undefined) return showsAfter(progress) ? 'after' : 'before'
  return change.after === undefined ? 'before' : 'after'
}
