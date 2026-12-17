// A move tried on some segments, kept if it passes and otherwise undone: routing's one way of undoing a move.
import {build, restoreDrawing} from './build.js'
import type {RoutingContext} from './context.js'
import {resetPlan, type Segment} from './segment.js'

/**
 * How a rejected move is undone. `redraw`: each segment's plan put back, and its route drawn again from it. `restore`:
 * each segment's plan, drawing and corridor (when it had one) put back as they were, drawing nothing, for a move that
 * only looked for its corridor again (whose search weighs other routes, so drawing again could find another).
 */
export type Undo = 'redraw' | 'restore'

/**
 * Tries a move on `segments`: runs `attempt` (which may return false: it found nothing to keep), then `accept`, and
 * keeps the move if both pass; otherwise undoes it (see `Undo`), in the order the segments are given. Whether it kept it.
 */
export function trial(
  ctx: RoutingContext,
  segments: readonly Segment[],
  attempt: () => unknown,
  accept?: () => boolean,
  undo: Undo = 'redraw',
): boolean {
  const saved = segments.map(segment => ({segment, plan: segment.plan, drawn: segment.drawn, corridor: ctx.state.corridors.get(segment)}))
  if (attempt() !== false && (!accept || accept())) return true
  for (const {segment, plan, drawn, corridor} of saved) {
    resetPlan(segment, plan)
    if (undo === 'redraw') build(ctx, segment)
    else restoreDrawing(ctx, segment, drawn, corridor)
  }
  return false
}
