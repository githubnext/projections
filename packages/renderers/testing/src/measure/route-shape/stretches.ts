// A route's path data read as stretches (straight runs and turns), and the way each leaves and arrives.
import {cubicMiddleWeights, halfTurnDegrees, routeShapeLimits} from '../route-craft/constants.js'
import {distance, line, type Cubic, type Point} from './path.js'

/** One stretch of a route as drafted: a straight run, or a turn with its radius, how far it turns and whether it is round. */
export type Stretch =
  | {kind: 'straight'; from: Point; to: Point; length: number; cubic: Cubic}
  | {kind: 'turn'; from: Point; to: Point; radius: number; degrees: number; quarter: boolean; cubic: Cubic}

/** How far a handle lies off the line between a cubic's ends. */
export function offLine(point: Point, a: Point, b: Point): number {
  const length = distance(a, b)
  return length ? Math.abs((point.x - a.x) * (b.y - a.y) - (point.y - a.y) * (b.x - a.x)) / length : distance(point, a)
}

/** Whether a direction runs across or along the page, within the limit's angle. */
export function squareToPage(from: Point, to: Point): boolean {
  const dx = Math.abs(to.x - from.x),
    dy = Math.abs(to.y - from.y)
  const off = Math.min(dx, dy)
  // Off square by too little to see (a sliver across a sub-pixel offset), or by a small enough angle.
  return off <= routeShapeLimits.unseen || off <= Math.max(dx, dy) * Math.tan((routeShapeLimits.squareDegrees * Math.PI) / halfTurnDegrees)
}

/** The direction a cubic leaves `end` along: its first handle that isn't on the end. */
export function tangent(end: Point, ...handles: Point[]): Point {
  return handles.find(point => distance(point, end) > routeShapeLimits.tolerance) ?? end
}

/** A cubic as a stretch: straight when its handles lie on its chord, else a turn, measured from its end tangents. */
export function stretchOf([p0, p1, p2, p3]: Cubic): Stretch | undefined {
  const chord = distance(p0, p3)
  // Only a cubic that stays at its start draws nothing: one whose ends meet may still draw a loop.
  if ([p1, p2, p3].every(point => distance(point, p0) < routeShapeLimits.tolerance)) return undefined
  if (
    chord >= routeShapeLimits.tolerance &&
    offLine(p1, p0, p3) < routeShapeLimits.tolerance &&
    offLine(p2, p0, p3) < routeShapeLimits.tolerance
  ) {
    return {kind: 'straight', from: p0, to: p3, length: chord, cubic: [p0, p1, p2, p3]}
  }
  const leaving = tangent(p0, p1, p2, p3),
    arriving = tangent(p3, p2, p1, p0)
  const d0 = {x: leaving.x - p0.x, y: leaving.y - p0.y},
    d1 = {x: p3.x - arriving.x, y: p3.y - arriving.y}
  const cos = (d0.x * d1.x + d0.y * d1.y) / (Math.hypot(d0.x, d0.y) * Math.hypot(d1.x, d1.y) || 1)
  const degrees = (Math.acos(Math.max(-1, Math.min(1, cos))) * halfTurnDegrees) / Math.PI
  // A quarter circle leaves square to the page and arrives square to it the other way, as far across as along, its
  // handles reaching their share of its radius. Read from its ends and handles, so a turn of a fraction of a unit,
  // whose handles' rounding hides its angle, reads as what it is.
  const dx = Math.abs(p3.x - p0.x),
    dy = Math.abs(p3.y - p0.y)
  const radius = (dx + dy) / 2
  const horizontal = (a: Point, b: Point) => Math.abs(b.x - a.x) >= Math.abs(b.y - a.y)
  const handles = [distance(p0, p1), distance(p2, p3)]
  // Each end's tangent heads toward the other end, as a quarter circle's do: a handle turned back is no quarter turn.
  const toward = (from: Point, handle: Point, to: Point) =>
    (handle.x - from.x) * (to.x - from.x) + (handle.y - from.y) * (to.y - from.y) > 0
  const quarter =
    toward(p0, leaving, p3) &&
    toward(p3, arriving, p0) &&
    squareToPage(p0, leaving) &&
    squareToPage(arriving, p3) &&
    horizontal(p0, leaving) !== horizontal(arriving, p3) &&
    Math.abs(dx - dy) <= routeShapeLimits.radius &&
    handles.every(handle => Math.abs(handle - radius * routeShapeLimits.quarterHandle) <= routeShapeLimits.radius)
  return {kind: 'turn', from: p0, to: p3, radius, degrees, quarter, cubic: [p0, p1, p2, p3]}
}

/** The unit vector from `a` toward `b`. */
export function unit(a: Point, b: Point): Point {
  const length = distance(a, b) || 1
  return {x: (b.x - a.x) / length, y: (b.y - a.y) / length}
}

/** The direction a piece leaves its start along, or arrives at its end along, and how far apart the points that settle it are. */
export interface Heading {
  direction: Point
  length: number
}

/** The way a piece leaves its start: a turn's first handle off it, or a straight piece's other end. */
export function leavingOf(part: Stretch): Heading {
  const toward = part.kind === 'turn' ? tangent(part.from, part.cubic[1], part.cubic[2], part.to) : part.to
  return {direction: unit(part.from, toward), length: distance(part.from, toward)}
}

/** The way a piece arrives at its end: a turn's last handle off it, or a straight piece's other end. */
export function arrivingOf(part: Stretch): Heading {
  const from = part.kind === 'turn' ? tangent(part.to, part.cubic[2], part.cubic[1], part.from) : part.from
  return {direction: unit(from, part.to), length: distance(from, part.to)}
}

/** How far a direction read between two points `length` apart may be off, in degrees: their rounding, across it. */
export const uncertainty = (length: number) => (Math.atan2(routeShapeLimits.tolerance, length) * halfTurnDegrees) / Math.PI

/**
 * Whether two headings are one way, within `routeShapeLimits.degrees` and what rounding hides of each (a sliver's
 * direction is barely known).
 */
export function oneWay(a: Heading, b: Heading): boolean {
  const allowed = Math.min(routeShapeLimits.degrees + uncertainty(a.length) + uncertainty(b.length), halfTurnDegrees)
  return a.direction.x * b.direction.x + a.direction.y * b.direction.y >= Math.cos((allowed * Math.PI) / halfTurnDegrees)
}

/** Whether the route heads on the same way across the join from `a` to `b`: the tangent arriving and the one leaving. */
export const sameWay = (a: Stretch, b: Stretch) => oneWay(arrivingOf(a), leavingOf(b))

/** The way across or along the page nearest a direction (a unit vector). */
export function pageAxis(direction: Point): Point {
  return Math.abs(direction.x) >= Math.abs(direction.y) ? {x: Math.sign(direction.x), y: 0} : {x: 0, y: Math.sign(direction.y)}
}

/** Whether straight piece `b` runs on from `a` along one line: it starts where `a` ends, on the line through both. */
function continues(a: Extract<Stretch, {kind: 'straight'}>, b: Extract<Stretch, {kind: 'straight'}>): boolean {
  const {tolerance} = routeShapeLimits
  return distance(a.to, b.from) <= tolerance && offLine(a.to, a.from, b.to) <= tolerance && sameWay(a, b)
}

/** The point halfway along a cubic's parameter. */
function cubicMiddle([p0, p1, p2, p3]: Cubic): Point {
  const weights = cubicMiddleWeights
  return {
    x: weights[0] * p0.x + weights[1] * p1.x + weights[1] * p2.x + weights[0] * p3.x,
    y: weights[0] * p0.y + weights[1] * p1.y + weights[1] * p2.y + weights[0] * p3.y,
  }
}

/** The circle a turn's arc lies on, from its ends and the way it leaves (a circle tangent there through its end). */
function circleOf(from: Point, leaving: Point, to: Point): {centre: Point; radius: number} | undefined {
  const chord = {x: to.x - from.x, y: to.y - from.y}
  // The side it turns to, and the normal toward the centre.
  const side = Math.sign(leaving.x * chord.y - leaving.y * chord.x)
  const along = leaving.x * chord.x + leaving.y * chord.y,
    across = Math.abs(leaving.x * chord.y - leaving.y * chord.x)
  if (!side || across < routeShapeLimits.tolerance) return undefined
  const radius = (along * along + across * across) / (2 * across)
  return {centre: {x: from.x - side * leaving.y * radius, y: from.y + side * leaving.x * radius}, radius}
}

/** A straight run from `from` to `to`, as a cubic with its handles on its thirds. */
function straightFrom(from: Point, to: Point): Stretch {
  return {kind: 'straight', from, to, length: distance(from, to), cubic: line(from, to)}
}

/** A straight piece short enough to be a sliver of a turn: shorter than a standard turn's radius. */
const sliver = (part: Stretch) => part.kind === 'straight' && part.length < routeShapeLimits.standardRadius

/** A straight piece read as a piece of a turn (see `mergeArcs`): its cubic as it is, turning by no more than it shows. */
function asTurn(part: Stretch): Stretch {
  if (part.kind === 'turn') return part
  return {kind: 'turn', from: part.from, to: part.to, radius: 0, degrees: 0, quarter: false, cubic: part.cubic}
}

/**
 * The stretches with each run of turns that draw one circular arc between them merged into that arc: pieces that
 * don't each read as a quarter turn, joined without a kink, turning the same way and at most a quarter turn together,
 * every end on one circle (within `routeShapeLimits.tolerance`). A chain split into
 * pieces where a morph's two routes are cut to correspond (the kit's spline alignment) draws the same curve, so it is
 * read as the turn it is; so is a straight run cut in pieces, merged into one run.
 */
export function mergeArcs(parts: readonly Stretch[]): Stretch[] {
  const merged: Stretch[] = []
  // The turn pieces of the arc being read, and the arc they make so far.
  let run: Stretch[] = []
  let arc: Stretch | undefined
  const close = () => {
    if (arc) merged.push(arc)
    else merged.push(...run)
    run = []
    arc = undefined
  }
  for (const part of parts) {
    // A short straight piece at either end of a run of turn pieces may be a sliver of their arc, cut where rounding
    // flattens it: it is read as one of them when it lies on their circle.
    const ending = sliver(part) && run.length > 0 ? arcFrom([...run, asTurn(part)]) : undefined
    if (ending) {
      run.push(asTurn(part))
      arc = ending
      continue
    }
    const before = merged.at(-1)
    const opening = part.kind === 'turn' && run.length === 0 && before && sliver(before) ? arcFrom([asTurn(before), part]) : undefined
    if (before && opening) {
      merged.pop()
      run = [asTurn(before), part]
      arc = opening
      continue
    }
    const previous = run.at(-1)
    // A cut inside a turn: every turn the kit draws starts and ends square to the page, so pieces that meet heading
    // square to it are turns of their own.
    const joins =
      part.kind === 'turn' && previous !== undefined && sameWay(previous, part) && !squareToPage({x: 0, y: 0}, leavingOf(part).direction)
    const longer = joins ? arcFrom([...run, part]) : undefined
    if (longer) {
      run.push(part)
      arc = longer
      continue
    }
    close()
    const last = merged.at(-1)
    // A straight run cut in pieces is one run.
    if (part.kind === 'straight' && last?.kind === 'straight' && continues(last, part)) {
      merged[merged.length - 1] = straightFrom(last.from, part.to)
    } else if (part.kind === 'turn') run = [part]
    else merged.push(part)
  }
  close()
  return merged
}

/**
 * The one arc a run of turn pieces draws, if they lie on one circle (each piece's end and middle, within
 * `routeShapeLimits.tolerance`), turn one way and together turn at most a quarter: as a single cubic stretch.
 */
function arcFrom(pieces: readonly Stretch[]): Stretch | undefined {
  const first = pieces[0],
    last = pieces.at(-1)
  if (!first || !last) return undefined
  const leaving = leavingOf(first).direction,
    arriving = arrivingOf(last).direction
  const circle = circleOf(first.from, leaving, last.to)
  if (!circle) return undefined
  const onCircle = (point: Point) => Math.abs(distance(point, circle.centre) - circle.radius) <= routeShapeLimits.tolerance
  const sense = (piece: Stretch) => {
    const out = leavingOf(piece).direction,
      into = arrivingOf(piece).direction
    return Math.sign(out.x * into.y - out.y * into.x)
  }
  // Pieces of a quarter turn at most, each on the circle at its end and its middle: a whole quarter turn is read as it
  // is, and two that meet are two turns.
  // A sliver flattened by rounding turns no visible way: it takes the run's.
  const turning = pieces.map(sense).find(Boolean) ?? 0
  const piece = (part: Stretch) =>
    part.kind === 'turn' && !part.quarter && onCircle(part.to) && onCircle(cubicMiddle(part.cubic)) && [0, turning].includes(sense(part))
  if (!pieces.every(piece)) return undefined
  const angle = Math.acos(Math.max(-1, Math.min(1, leaving.x * arriving.x + leaving.y * arriving.y)))
  if ((angle * halfTurnDegrees) / Math.PI > halfTurnDegrees / 2 + routeShapeLimits.degrees) return undefined
  const handle = routeShapeLimits.arcHandle(angle) * circle.radius
  return stretchOf([
    first.from,
    {x: first.from.x + leaving.x * handle, y: first.from.y + leaving.y * handle},
    {x: last.to.x - arriving.x * handle, y: last.to.y - arriving.y * handle},
    last.to,
  ])
}
