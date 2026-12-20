// Routes out of one card drawn differently leave from ports of their own: a move that gives one up hides a line.
import type {RoutingContext, Segment} from './context.js'
import {drawnDifferently, leavesPort} from './keys.js'

/**
 * Whether `segment`'s route still leaves from the port it was given. Routes out of a card drawn differently leave from
 * ports of their own (see `leaveByBundle`), but one that falls back to ELK's course around the cards leaves from the
 * face's middle, on another's port, where one line hides the other's first leg: a move that does so untangles nothing,
 * since a hidden line is worse than any crossing.
 */
export function keepsPort(ctx: Pick<RoutingContext, 'state'>, segment: Segment): boolean {
  const first = segment.route?.[0]
  if (!first) return true
  const apart = ctx.state.all().some(other => other.from === segment.from && drawnDifferently(other, segment))
  return !apart || leavesPort(first, segment.start)
}
