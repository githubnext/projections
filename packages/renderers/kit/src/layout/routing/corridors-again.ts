// Corridor routes placed again once every other route is in place: a pass of routing.
import {trackSpacing} from '../../routes/tracks.js'
import type {Spline} from '../../splines.js'
import {build} from './build.js'
import {routing, type RoutingContext, type RoutingGeometry, type RoutingState, type Segment} from './context.js'
import {spansOverlap} from './keys.js'

/**
 * Routes through a corridor (see `corridorRoute`) whose turns run on another card's runs, placed again now that every
 * other route is in place: one built before the routes around it turns where they run later, and `separateRuns` moves
 * only direct runs. Placed against them all, its turns keep a track off their runs, so the two read as lines of their
 * own rather than one line from either card.
 */
export function rebuildCorridors(geometry: RoutingGeometry, state: RoutingState): RoutingState {
  const ctx = routing(geometry, state)
  for (const list of ctx.state.segments.values()) {
    for (const segment of list) {
      if (!ctx.state.polishing()) return state
      const route = segment.route
      if (!route || route !== ctx.state.corridors.get(segment)?.route || !onOtherRuns(ctx, segment, route)) continue
      ctx.state.corridors.delete(segment)
      build(ctx, segment)
    }
  }
  return state
}

/** Whether a run of `route` across the layers lies on one of a route leaving another card, within half a track. */
function onOtherRuns(ctx: RoutingContext, segment: Segment, route: Spline): boolean {
  const others = ctx.state.all().flatMap(other => (other.from !== segment.from && other.route ? ctx.crossRuns(other.route) : []))
  return ctx
    .crossRuns(route)
    .some(run => others.some(other => Math.abs(other.along - run.along) < trackSpacing / 2 && spansOverlap(other, run)))
}
