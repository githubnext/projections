// Routes drawn differently pulled apart where one would hide the other: the last pass of routing.
import {routeRadius} from '../../routes/s-bend.js'
import {trackSpacing} from '../../routes/tracks.js'
import {courseIndex} from '../../routes/courses.js'
import type {RoutingContext, Segment} from './context.js'
import {aroundBoundaries, build} from './build.js'
import {drawnAs} from './keys.js'
import {acceptance, accepts} from './objective.js'
import {moveRun, restoreRun, runAt} from './runs.js'
import {positionTolerance, unhideAttempts, unhideLanes} from '../../constants.js'

/**
 * Last, where a route still runs along one drawn differently (each moved where it was best for its own gap, two turns can
 * still meet on one course), one of them moves off: a direct S's run along its band, a route through a corridor chosen
 * again with every other route in place. It crosses routes drawn differently if it must, as a hidden line is worse than
 * any crossing, and never comes to lie on a third route drawn differently. Each route is moved at most once.
 */
export function unhide(ctx: RoutingContext): void {
  const all = ctx.all().filter(segment => !!segment.route)
  const index = courseIndex<Segment>(drawnAs)
  for (const segment of all) index.set(segment, segment.route ?? [])
  const tried = new Set<Segment>()
  // Whether a segment, indexed again where it now runs, runs along none drawn differently.
  const clear = (segment: Segment) =>
    accepts(acceptance.unhide, undefined, {
      hidden: () => {
        index.set(segment, segment.route ?? [])
        return index.along(segment).length
      },
    })
  for (const a of all) {
    if (!ctx.polishing()) return
    for (const b of index.along(a)) {
      for (const segment of [b, a]) {
        if (tried.has(segment)) continue
        tried.add(segment)
        const moved = moveAway(ctx, segment, () => clear(segment))
        if (moved) break
      }
    }
  }
}

/** How a segment moves off a route drawn differently: its run along its band, its grid course a lane over, or rebuilt. */
function moveAway(ctx: RoutingContext, segment: Segment, clear: () => boolean): boolean {
  if (segment.band) return moveOff(ctx, segment, clear)
  if (ctx.boundaries.length && segment.route && segment.route === aroundBoundaries(ctx, segment)) return relane(ctx, segment, clear)
  return reroute(ctx, segment, clear)
}

/**
 * Moves a segment routed round the boundaries on their grid (`aroundBoundaries`) into a lane a track either side of the
 * gaps' middles, then two, to the first where `clear` holds; whether it moved.
 */
function relane(ctx: RoutingContext, segment: Segment, clear: () => boolean): boolean {
  const saved = segment.drawn
  if (!saved) return false
  for (let tracks = 1; tracks <= unhideLanes; tracks++) {
    for (const offset of [tracks * trackSpacing, -tracks * trackSpacing]) {
      const route = aroundBoundaries(ctx, segment, offset)
      if (!route) continue
      segment.drawn = {...saved, route}
      if (clear()) return true
    }
  }
  segment.drawn = saved
  clear()
  return false
}

/** Moves a segment's run along its band, nearest places first, to the first where `clear` holds; whether it moved. */
function moveOff(ctx: RoutingContext, segment: Segment, clear: () => boolean): boolean {
  const now = runAt(ctx, segment)
  if (!Number.isFinite(now) || !segment.band) return false
  const start = ctx.along(segment.start)
  const [low, high] = [start + segment.band[0] + routeRadius, start + segment.band[1] - routeRadius]
  const places: number[] = []
  for (let offset = trackSpacing / 2; places.length < 2 * unhideAttempts && offset <= high - low; offset += trackSpacing / 2) {
    for (const place of [now + offset, now - offset]) {
      if (place >= low - positionTolerance && place <= high + positionTolerance) places.push(place)
    }
  }
  const saved = segment.run
  for (const place of places.slice(0, unhideAttempts)) {
    if (!moveRun(ctx, segment, place, {alike: true})) continue
    if (clear()) return true
    restoreRun(ctx, segment, saved)
  }
  clear()
  return false
}

/**
 * Routes a segment that has no band (through a corridor, or ELK's course) again, its corridor chosen afresh now that every
 * other route is in place (see `corridorRoute`, which keeps off routes drawn differently); kept where `clear` holds,
 * else put back as it was. Whether it moved.
 */
function reroute(ctx: RoutingContext, segment: Segment, clear: () => boolean): boolean {
  const saved = segment.drawn
  const corridor = ctx.corridors.get(segment)
  ctx.corridors.delete(segment)
  build(ctx, segment)
  if (clear()) return true
  // The route drawn before, leaving where the new one does.
  const now = segment.drawn
  if (now) segment.drawn = {...saved, route: saved?.route ?? now.route, ...(now.start ? {start: now.start} : {})}
  if (corridor) ctx.corridors.set(segment, corridor)
  clear()
  return false
}
