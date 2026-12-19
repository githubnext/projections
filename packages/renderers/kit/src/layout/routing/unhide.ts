// Routes drawn differently pulled apart where one would hide the other: the last pass of routing.
import {routeRadius} from '../../routes/s-bend.js'
import {trackSpacing} from '../../routes/tracks.js'
import {courseIndex} from '../../routes/courses.js'
import {routing, type RoutingContext, type RoutingGeometry, type RoutingState, type Segment} from './context.js'
import {build} from './build.js'
import {drawnAs} from './keys.js'
import {acceptance, accepts} from './objective.js'
import {moveRun, runAt} from './runs.js'
import {trial} from './trial.js'
import {replan} from './segment.js'
import {positionTolerance, unhideAttempts, unhideLanes} from '../../constants.js'

/**
 * Last, where a route still runs along one drawn differently (each moved where it was best for its own gap, two turns can
 * still meet on one course), one of them moves off: a direct S's run along its band, a route through a corridor chosen
 * again with every other route in place. It crosses routes drawn differently if it must, as a hidden line is worse than
 * any crossing, and never comes to lie on a third route drawn differently. Each route is moved at most once.
 */
export function unhide(geometry: RoutingGeometry, state: RoutingState): RoutingState {
  const ctx = routing(geometry, state)
  const all = ctx.state.all().filter(segment => !!segment.route)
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
    if (!ctx.state.polishing()) return state
    for (const b of index.along(a)) {
      for (const segment of [b, a]) {
        if (tried.has(segment)) continue
        tried.add(segment)
        const moved = moveAway(ctx, segment, () => clear(segment))
        if (moved) break
      }
    }
  }
  return state
}

/** How a segment moves off a route drawn differently: its run along its band, its grid course a lane over, or rerouted. */
function moveAway(ctx: RoutingContext, segment: Segment, clear: () => boolean): boolean {
  if (segment.band) return moveOff(ctx, segment, clear)
  if (onGrid(ctx, segment)) return relane(ctx, segment, clear)
  return reroute(ctx, segment, clear)
}

/** Whether a segment is drawn round the boundaries on their grid (`RoutingGeometry.gridRoute`), in the gaps' middles. */
function onGrid(ctx: RoutingContext, segment: Segment): boolean {
  return ctx.boundaries.length > 0 && !!segment.route && segment.route === ctx.gridRoute(segment, segment.grid ?? 0, segment.start)
}

/**
 * Moves a segment drawn round the boundaries on their grid into a lane a track either side of the gaps' middles, then
 * two (`RoutePlan.grid`), to the first where `clear` holds; whether it moved.
 */
function relane(ctx: RoutingContext, segment: Segment, clear: () => boolean): boolean {
  const lanes = Array.from({length: unhideLanes}, (_, index) => (index + 1) * trackSpacing).flatMap(offset => [offset, -offset])
  for (const offset of lanes) {
    const kept = trial(
      ctx,
      [segment],
      () => {
        if (!ctx.gridRoute(segment, offset, segment.start)) return false
        replan(segment, {grid: offset})
        build(ctx, segment)
        return true
      },
      clear,
    )
    if (kept) return true
  }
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
  // Kept at the first place it moves to and runs clear there; else back where it was.
  for (const place of places.slice(0, unhideAttempts)) if (moveRun(ctx, segment, place, {alike: true, keep: clear})) return true
  clear()
  return false
}

/**
 * Routes a segment that has no band (through a corridor, or ELK's course) again, its corridor chosen afresh now that every
 * other route is in place (see `corridorRoute`, which keeps off routes drawn differently); kept where `clear` holds,
 * else put back as it was. Whether it moved.
 */
function reroute(ctx: RoutingContext, segment: Segment, clear: () => boolean): boolean {
  const kept = trial(
    ctx,
    [segment],
    () => {
      ctx.state.corridors.delete(segment)
      build(ctx, segment)
    },
    clear,
    'restore',
  )
  if (!kept) clear()
  return kept
}
