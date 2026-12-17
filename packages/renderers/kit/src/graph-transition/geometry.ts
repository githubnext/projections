// Where a staged graph transition's layout is at a moment: settled on one layout, or moving between two.
import type {GraphLayout} from '../layout.js'
import type {Spline} from '../splines.js'
import {type StepWindows, moveEasing} from '../stages.js'
import {interpolate} from './morph.js'
import {moveProgressSteps} from '../constants.js'
export {VISIBLE} from '../constants.js'

/** A route's drawing `mix` of the way through a move. */
export type RouteMorph = (mix: number) => Spline

/**
 * One move between two layouts, the routes it redraws rather than morphs (`redraw`, see `crossingMorphs`), and the
 * routes a plain morph can't carry that one matched turn by turn does instead, drawn in full (`morphs`, see
 * `clearMorphs`).
 */
export interface LayoutMove {
  easing: StepWindows['easing']
  time: number
  radius: number
  before: GraphLayout
  after: GraphLayout
  redraw: ReadonlySet<string>
  morphs: ReadonlyMap<string, RouteMorph>
}

export interface Geometry {
  from: GraphLayout
  to: GraphLayout
  mix: number
  width: number
  height: number
  redraw?: ReadonlySet<string>
  morphs?: ReadonlyMap<string, RouteMorph>
}

/** The progress at which a move (`move`) reaches `mix`, however it eases: the inverse of `geometry`'s mix. */
export function moveProgress(move: Pick<LayoutMove, 'easing' | 'time' | 'radius'>, mix: number): number {
  let [low, high] = [0, 1]
  for (let step = 0; step < moveProgressSteps; step++) {
    const middle = (low + high) / 2
    if (moveEasing(move.easing, middle) < mix) low = middle
    else high = middle
  }
  return move.time - move.radius + 2 * move.radius * ((low + high) / 2)
}

export function geometry(events: readonly LayoutMove[], initial: GraphLayout, progress: number): Geometry {
  let settled = initial
  for (const event of events) {
    const start = event.time - event.radius
    const end = event.time + event.radius
    if (progress < start) break
    if (progress <= end && end > start) {
      const fraction = (progress - start) / (end - start)
      const mix = moveEasing(event.easing, fraction)
      return {
        from: event.before,
        to: event.after,
        mix,
        redraw: event.redraw,
        morphs: event.morphs,
        width: interpolate(event.before.width, event.after.width, mix),
        height: interpolate(event.before.height, event.after.height, mix),
      }
    }
    settled = event.after
  }
  return {from: settled, to: settled, mix: 0, width: settled.width, height: settled.height}
}
