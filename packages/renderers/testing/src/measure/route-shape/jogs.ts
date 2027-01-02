// Sideways jogs among a route's stretches: brief S's, and jogs too small for path data to draw.
import {halfTurnDegrees, routeShapeLimits} from '../route-craft/constants.js'
import {distance, type Point} from './path.js'
import {arrivingOf, leavingOf, pageAxis, squareToPage, unit, type Heading, type Stretch} from './stretches.js'

/** One bend of a brief S, measured from the end where it runs square to the page (`square`, a unit vector along it). */
interface Bend {
  radius: number
  degrees: number
  circular: boolean
}

/**
 * A bend from `square` (a unit vector square to the page at one of its ends) as a circular arc: its radius and angle
 * from its chord (a circle tangent to `square` there), and whether its handles reach what a circular arc's do.
 */
function bendOf(turn: Extract<Stretch, {kind: 'turn'}>, square: Point): Bend {
  const [p0, p1, p2, p3] = turn.cubic
  const chord = {x: p3.x - p0.x, y: p3.y - p0.y}
  const along = Math.abs(chord.x * square.x + chord.y * square.y),
    across = Math.abs(chord.x * square.y - chord.y * square.x)
  const radius = across > 0 ? (along * along + across * across) / (2 * across) : Infinity
  const angle = 2 * Math.atan2(across, along)
  const reach = routeShapeLimits.arcHandle(angle) * radius
  const leeway = Math.max(routeShapeLimits.radius, reach * routeShapeLimits.briefLeeway)
  const circular = [distance(p0, p1), distance(p2, p3)].every(handle => Math.abs(handle - reach) <= leeway)
  return {radius, degrees: (angle * halfTurnDegrees) / Math.PI, circular}
}

/** A brief S found among a route's stretches: the stretches it spans, and whether it keeps within a brief S's bounds. */
export interface Brief {
  /** The index of its first bend and of its last. */
  first: number
  last: number
  /** How far it shifts across and reaches along, and its slant's length, rounded; set only where it isn't brief. */
  swoop?: {shift: number; extent: number; slant: number}
}

/**
 * The brief S starting at `index`, if one does: a bend leaving square to the page and turning less than a quarter (or,
 * shifting just under two turns, about a quarter), a straight slant (or none, and at any angle), and a bend of the same radius and angle back to the same direction. It keeps within a
 * brief S's bounds (the kit's `briefSpline`) when it shifts less than two standard turns, its bends are no wider than
 * a standard turn, its slant is at most `briefSlant` and it reaches no further along than two standard turns.
 */
export function briefAt(parts: readonly Stretch[], index: number): Brief | undefined {
  const first = parts[index]
  if (first?.kind !== 'turn') return undefined
  const [p0, p1] = first.cubic
  const leaving = unit(p0, p1)
  if (!squareToPage(p0, p1)) return undefined
  // Its slant, if any: a straight piece between the bends, read whatever its angle (a slant across less than
  // `routeShapeLimits.unseen`, as a bend's room-limited S draws, reads as square to the page).
  const middle = parts[index + 1]
  const slanted = middle?.kind === 'straight'
  const last = index + (slanted ? 2 : 1)
  const second = parts[last]
  // Two quarter turns are read as turns. One bend of an S shifting just under two turns can read as a quarter turn
  // (its slant, a fraction of a unit, merged into it) while its pair reads a degree or so short of one.
  if (second?.kind !== 'turn' || (first.quarter && second.quarter)) return undefined
  const [, , q2, q3] = second.cubic
  if (!squareToPage(q2, q3)) return undefined
  const arriving = unit(q2, q3)
  // The S runs on the way it came: an S, not a U or a turn.
  if (leaving.x * arriving.x + leaving.y * arriving.y < Math.cos((routeShapeLimits.degrees * Math.PI) / halfTurnDegrees)) return undefined
  const a = bendOf(first, leaving),
    b = bendOf(second, arriving)
  const {standardRadius, radius: leeway, degrees, briefLeeway, briefSlant} = routeShapeLimits
  const alike =
    a.circular &&
    b.circular &&
    Math.abs(a.degrees - b.degrees) <= Math.max(degrees, a.degrees * briefLeeway) &&
    Math.abs(a.radius - b.radius) <= Math.max(leeway, a.radius * briefLeeway)
  if (!alike || a.degrees > halfTurnDegrees / 2 + degrees) return undefined
  const span = {x: second.to.x - first.from.x, y: second.to.y - first.from.y}
  const extent = Math.abs(span.x * leaving.x + span.y * leaving.y),
    shift = Math.abs(span.x * leaving.y - span.y * leaving.x)
  const slant = slanted ? middle.length : 0
  const brief =
    shift < 2 * standardRadius &&
    Math.min(a.radius, b.radius) <= standardRadius + Math.max(leeway, standardRadius * briefLeeway) &&
    slant <= briefSlant &&
    extent <= 2 * standardRadius + leeway
  const round = (value: number) => Math.round(value * routeShapeLimits.precision) / routeShapeLimits.precision
  return brief ? {first: index, last} : {first: index, last, swoop: {shift: round(shift), extent: round(extent), slant: round(slant)}}
}

/**
 * The last piece of an unseen jog starting at `index`, if one does: pieces that shift the route less than
 * `routeShapeLimits.unseenJog` across the way it runs into them (as the piece before arrives, or at the route's start
 * as the first leaves, square to the page), reaching no further along than two standard turns, and back onto
 * that way (or to the route's end). Path data rounded to hundredths draws a brief S that small as short straight
 * pieces, so their angles say nothing about its shape, or as one straight piece a little off square.
 */
export function unseenJogAt(parts: readonly Stretch[], index: number): number | undefined {
  const before = parts[index - 1],
    start = parts[index]
  if (!start) return undefined
  const {standardRadius, radius: leeway, unseenJog, degrees, tolerance} = routeShapeLimits
  // Whether a heading runs along `axis`, by no more than the angle two runs that are one may differ by.
  const along = (axis: Point, heading: Heading) =>
    axis.x * heading.direction.x + axis.y * heading.direction.y >= Math.cos((degrees * Math.PI) / halfTurnDegrees)
  for (const [last, piece] of parts.entries()) {
    if (last < index) continue
    const next = parts[last + 1]
    // At the route's start, the way across or along the page its first piece leaves nearest.
    const into = before ? arrivingOf(before) : leavingOf(start)
    if (before && !squareToPage({x: 0, y: 0}, into.direction)) return undefined
    const axis = pageAxis(into.direction)
    const span = {x: piece.to.x - start.from.x, y: piece.to.y - start.from.y}
    const reach = span.x * axis.x + span.y * axis.y,
      across = Math.abs(span.x * axis.y - span.y * axis.x)
    // Every point of the piece (a turn's handles too) inside the jog's envelope: no bulge out and back passes as unseen.
    const inside = (point: Point) => {
      const offset = {x: point.x - start.from.x, y: point.y - start.from.y}
      const ahead = offset.x * axis.x + offset.y * axis.y
      return ahead >= -tolerance && ahead <= 2 * standardRadius + leeway && Math.abs(offset.x * axis.y - offset.y * axis.x) < unseenJog
    }
    const points = piece.kind === 'turn' ? piece.cubic : [piece.from, piece.to]
    if (reach > 2 * standardRadius + leeway || across >= unseenJog || !points.every(inside)) return undefined
    // On through the next piece while it is off the way, or a little off square (a bend rounded into a straight piece).
    if (next && (!along(axis, leavingOf(next)) || (next.kind === 'straight' && !squareToPage(next.from, next.to)))) continue
    // A jog: some piece in it doesn't run on along the page, or runs off square (its bends, rounded, merged into it).
    const jogs = parts
      .slice(index, last + 1)
      .some(part => part.kind === 'turn' || !along(axis, leavingOf(part)) || !squareToPage(part.from, part.to))
    return reach > 0 && jogs ? last : undefined
  }
  return undefined
}
