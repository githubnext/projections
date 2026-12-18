// Builds one segment's route: one S through a clear gap, else a corridor between cards, else ELK's course.
import {arrowHeadReach} from '../../arrowhead.js'
import type {Point} from '../../edge-arrows.js'
import {gappedBend, routeRadius, routeTail} from '../../routes/s-bend.js'
import {portInset} from '../../routes/ports.js'
import {smoothRoute} from '../../routes/smooth.js'
import {roundedSpline} from '../geometry.js'
import type {Spline} from '../../splines.js'
import {routeClearance, type DrawnRoute, type RoutingContext, type Segment} from './context.js'
import {corridorRoute} from './corridor.js'
import {tailSpanParts, pixelTolerance, layoutEpsilon, openGapLeast, positionTolerance} from '../../constants.js'
import {boundaryRoute} from './boundaries.js'
import {routingWork} from '../routing-work.js'

/**
 * Where a card's only route out leaves it: across from the port it enters, when that lies on the card's out face
 * (clear of its corners), so the route runs straight; otherwise the middle of the face.
 */
function slide(ctx: RoutingContext, segment: Segment) {
  const {along, across, at, box, breadth, outPort} = ctx
  const middle = across(box(segment.from)),
    wanted = across(segment.end!)
  const reach = breadth(segment.from) / 2 - portInset
  return at(along(outPort(segment.from)), Math.abs(wanted - middle) <= reach + layoutEpsilon ? wanted : middle)
}

// Along-axis gaps between the cards that lie across a route's span, widest first: where one S can turn.
function gaps(ctx: RoutingContext, segment: Segment, start: Point, end: Point) {
  const {along, across, at, box, depth, breadth, cardsNear} = ctx
  const s0 = along(start),
    f0 = along(end) - (segment.lead ? arrowHeadReach : 0)
  const low = Math.min(across(start), across(end)) - routeClearance,
    high = Math.max(across(start), across(end)) + routeClearance
  const blocked: [number, number][] = []
  const [corner, opposite] = [at(Math.min(s0, f0), low), at(Math.max(s0, f0), high)]
  for (const id of cardsNear(
    Math.min(corner.x, opposite.x),
    Math.max(corner.x, opposite.x),
    Math.min(corner.y, opposite.y),
    Math.max(corner.y, opposite.y),
  )) {
    if (id === segment.from || id === segment.to) continue
    const card = box(id)
    if (across(card) + breadth(id) / 2 < low || across(card) - breadth(id) / 2 > high) continue
    const near = along(card) - depth(id) / 2 - routeClearance,
      far = along(card) + depth(id) / 2 + routeClearance
    if (far > s0 && near < f0) blocked.push([Math.max(s0, near), Math.min(f0, far)])
  }
  blocked.sort((a, b) => a[0] - b[0])
  const open: [number, number][] = []
  let cursor = s0
  for (const [near, far] of blocked) {
    if (near > cursor) open.push([cursor, near])
    cursor = Math.max(cursor, far)
  }
  if (f0 > cursor) open.push([cursor, f0])
  return open
    .filter(([near, far]) => far - near >= openGapLeast)
    .toSorted((a, b) => b[1] - b[0] - (a[1] - a[0]) || b[0] - a[0])
    .map(([near, far]) => [near - s0, far - s0] as const)
}

/** A segment's route drawn from its plan, and the corridor it looked for, if it looked (see `RoutingContext.corridors`). */
export interface Drawing {
  drawn: DrawnRoute
  corridor?: Corridor | undefined
}

/** A corridor route found for a segment's ports (`memo`), or found to be none. */
interface Corridor {
  memo: string
  route: Spline | undefined
}

/**
 * Draws a segment's route from its plan, against the cards and every other route, without changing anything: one S
 * through a clear gap, else a corridor between cards, else ELK's course (see `build`).
 */
export function draw(ctx: RoutingContext, segment: Segment): Drawing {
  const {along, axis, clear, firstGap} = ctx
  const start = segment.slides ? slide(ctx, segment) : segment.plan.start,
    end = segment.end!
  // A card's only route out leaves across from its port: its drawn route leaves there, not at its plan's start.
  const drawnAt = (drawn: DrawnRoute): DrawnRoute => (segment.slides ? {...drawn, start} : drawn)
  const own = [segment.from, segment.to]
  // One S, turning in the gap right after its source (so every route leaving one card the same way turns together:
  // one trunk), then running straight to its target; or across the whole span, or through the widest gap between
  // rows of cards that leaves it clear.
  const span = along(end) - (segment.lead ? arrowHeadReach : 0) - along(start)
  const tail = Math.min(routeTail, span / tailSpanParts)
  const first = firstGap(segment.from) - along(start) - arrowHeadReach
  const candidates: (readonly [number, number])[] = [
    ...(!segment.late && first < span - pixelTolerance && first > 2 * routeRadius + tail ? [[0, first] as const] : []),
    [0, span],
    ...gaps(ctx, segment, start, end),
  ]
  // On a grid, whose courses around the cards go around them all (see `snapToGrid`), a route around the cards takes a
  // corridor between them where there is one, else one S like any other.
  const gridded = segment.around && ctx.input.grid
  let found: Corridor | undefined
  if (gridded) {
    found = corridor(ctx, segment, start, own)
    if (found?.route) return {drawn: drawnAt({route: found.route}), corridor: found}
  }
  for (const [gapFrom, gapTo] of segment.around && !gridded ? [] : candidates) {
    const from = Math.max(gapFrom, tail),
      to = gapTo
    // A run moves off the band's middle only as far as both turns keep the full radius.
    const freedom = Math.max(0, (to - from) / 2 - routeRadius)
    const track = segment.run === undefined ? 0 : Math.max(-freedom, Math.min(freedom, segment.run - (from + to) / 2))
    const route = gappedBend(start, end, axis, from, to, {lead: segment.lead, track, joined: !ctx.cards.has(segment.from)})
    if (route && clear(route, own) && ctx.keeps(segment, route)) {
      return {drawn: drawnAt({route, bend: [from, span - to], band: [from, to], ...(track ? {track} : {})}), corridor: found}
    }
  }
  // Past cards in the way: an S into a clear corridor between them, straight along it, and an S into the port,
  // through the corridor that crosses fewest routes sharing an end with this one, then the shortest.
  if (!segment.around) {
    found = corridor(ctx, segment, start, own)
    if (found?.route) return {drawn: drawnAt({route: found.route}), corridor: found}
  }
  return {drawn: drawnAt({route: elkCourse(ctx, segment, start, own)}), corridor: found}
}

/** Draws a segment's route from its plan (`draw`) and keeps it, with the corridor it looked for. */
export function build(ctx: RoutingContext, segment: Segment): void {
  const {drawn, corridor: found} = draw(ctx, segment)
  if (found) ctx.corridors.set(segment, found)
  segment.drawn = drawn
}

/**
 * The corridor route for a segment leaving from `start` (see `corridorRoute`), found once for the same ports (its
 * choice weighs other routes only to break ties); undefined when there is nothing to look for: its target is no card,
 * or the pass may no longer polish (`RoutingContext.polishing`).
 */
function corridor(ctx: RoutingContext, segment: Segment, start: Point, own: readonly string[]): Corridor | undefined {
  if (!ctx.cards.has(segment.to) || !ctx.polishing()) return undefined
  const end = segment.end!
  const memo = `${start.x},${start.y},${end.x},${end.y},${segment.late ?? ''}`
  const known = ctx.corridors.get(segment)
  if (known?.memo === memo) return known
  const found = corridorRoute(ctx, segment, start, own)
  // A corridor that runs along or through a boundary is no corridor for this route.
  return {memo, route: found && ctx.keeps(segment, found) ? found : undefined}
}

/** ELK's course, moved onto this segment's ports where its first and last legs run along the axis. */
function elkCourse(ctx: RoutingContext, segment: Segment, start: Point, own: readonly string[]) {
  const {along, across, at, axis, clear} = ctx
  const end = segment.end!
  const polyline = ctx.input.polylines.get(segment.key)
  if (!polyline) throw new Error(`Graph layout did not produce a route for "${segment.key}".`)
  const course = polyline.map(point => ({...point}))
  const alongLeg = (a: Point, b: Point) => Math.abs(across(a) - across(b)) < positionTolerance
  if (course.length >= 2 && alongLeg(course[0]!, course[1]!) && Math.abs(along(course[0]!) - along(start)) < 1) {
    course[1] = at(along(course[1]!), across(start))
    course[0] = start
  }
  const n = course.length
  if (n >= 2 && alongLeg(course[n - 2]!, course[n - 1]!) && Math.abs(along(course[n - 1]!) - along(end)) < 1) {
    course[n - 2] = at(along(course[n - 2]!), across(end))
    course[n - 1] = end
  }
  const moved = smoothRoute(course, axis, {lead: segment.lead})
  // A leg moved onto a port must stay clear of cards and keep to the boundaries round them.
  if (moved && clear(moved, own) && ctx.keeps(segment, moved)) return moved
  // Among boundaries, the course round the cards and boundaries on their grid, which keeps to them and to the port;
  // otherwise, and failing that, ELK's own course.
  const elk = smoothRoute(polyline, axis, {lead: segment.lead}) ?? roundedSpline(polyline)
  return (ctx.boundaries.length ? aroundBoundaries(ctx, segment, 0, start) : undefined) ?? (moved && clear(moved, own) ? moved : elk)
}

/**
 * A segment's route from `start` round the cards on their grid, keeping to the boundaries round them (see
 * `boundaryRoute`): down the middle of the gaps between them, or `offset` across from it.
 */
export function aroundBoundaries(ctx: RoutingContext, segment: Segment, offset = 0, start: Point = segment.start): Spline | undefined {
  const {end} = segment
  if (!end) return undefined
  const key = `${start.x},${start.y},${end.x},${end.y},${segment.lead},${segment.from},${segment.to},${offset}`
  if (ctx.gridRoutes.has(key)) return ctx.gridRoutes.get(key)
  routingWork.boundaryRoutes++
  const cards = [...ctx.cards].map(id => ctx.cornerBox(id))
  const facing = {x: -ctx.axis.x, y: -ctx.axis.y}
  const route = boundaryRoute(start, end, {leaving: ctx.axis, facing}, cards, ctx.boundaries, ctx.ownOf(segment), segment.lead, offset)
  ctx.gridRoutes.set(key, route)
  return route
}

/** `segment` routed round the cards and boundaries on their grid (`aroundBoundaries`); whether that untangled the pair (else it's put back). */
export function roundBoundaries(ctx: RoutingContext, segment: Segment, fixed: () => boolean): boolean {
  const saved = segment.drawn
  const around = aroundBoundaries(ctx, segment)
  if (!around || !saved) return false
  // Drawn round them in place, as `reroute` puts a route back: its plan, built again, draws what it drew before.
  segment.drawn = {route: around, ...(saved.start ? {start: saved.start} : {})}
  if (fixed()) return true
  build(ctx, segment)
  return false
}

/** Among boundaries, the first of `segments` whose course round them on their grid untangles the pair (`roundBoundaries`). */
export function roundEither(ctx: RoutingContext, segments: readonly Segment[], fixed: () => boolean): boolean {
  return ctx.boundaries.length > 0 && segments.some(segment => roundBoundaries(ctx, segment, fixed))
}

/** Whether a segment's route is one S, turning on a band (it is rebuilt in place, so read it afresh). */
export const turns = (segment: Segment): boolean => segment.band !== undefined
