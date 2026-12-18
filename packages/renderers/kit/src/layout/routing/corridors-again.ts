// Corridor routes placed again once every other route is in place: a pass of routing.
import {trackSpacing} from '../../routes/tracks.js'
import type {Spline} from '../../splines.js'
import {build} from './build.js'
import type {RoutingContext, Segment} from './context.js'
import {spansOverlap} from './keys.js'

/**
 * Routes through a corridor (see `corridorRoute`) whose turns run on another card's runs, placed again now that every
 * other route is in place: one built before the routes around it turns where they run later, and `separateRuns` moves
 * only direct runs. Placed against them all, its turns keep a track off their runs, so the two read as lines of their
 * own rather than one line from either card.
 */
export function rebuildCorridors(ctx: RoutingContext): void {
  for (const list of ctx.segments.values()) {
    for (const segment of list) {
      if (!ctx.polishing()) return
      const route = segment.route
      if (!route || route !== ctx.corridors.get(segment)?.route || !onOtherRuns(ctx, segment, route)) continue
      ctx.corridors.delete(segment)
      build(ctx, segment)
    }
  }
}

/** Whether a run of `route` across the layers lies on one of a route leaving another card, within half a track. */
function onOtherRuns(ctx: RoutingContext, segment: Segment, route: Spline): boolean {
  const others = ctx.all().flatMap(other => (other.from !== segment.from && other.route ? ctx.crossRuns(other.route) : []))
  return ctx
    .crossRuns(route)
    .some(run => others.some(other => Math.abs(other.along - run.along) < trackSpacing / 2 && spansOverlap(other, run)))
}
