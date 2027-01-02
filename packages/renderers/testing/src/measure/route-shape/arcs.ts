// Pieces of a route's path data read as the turns and runs they draw: a turn cut in pieces read as the one arc it is.
import {cubicMiddleWeights, halfTurnDegrees, routeShapeLimits} from '../route-craft/constants.js'
import {distance, line, type Cubic, type Point} from './path.js'
import {arrivingOf, leavingOf, offLine, sameWay, squareToPage, stretchOf, type Stretch} from './stretches.js'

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
  // The turn pieces of the arc being read (a straight sliver as `asTurn` reads it), and the arc they make so far.
  let run: Stretch[] = []
  let arc: Stretch | undefined
  // The pieces of `run` as they were read: a sliver as the straight piece it is.
  let read: Stretch[] = []
  const close = () => {
    if (arc) merged.push(...unslivered(arc, run, read))
    else merged.push(...run)
    run = []
    read = []
    arc = undefined
  }
  for (const part of parts) {
    // A short straight piece at either end of a run of turn pieces may be a sliver of their arc, cut where rounding
    // flattens it: it is read as one of them when it lies on their circle.
    const ending = sliver(part) && run.length > 0 ? arcFrom([...run, asTurn(part)]) : undefined
    if (ending) {
      run.push(asTurn(part))
      read.push(part)
      arc = ending
      continue
    }
    const before = merged.at(-1)
    const opening = part.kind === 'turn' && run.length === 0 && before && sliver(before) ? arcFrom([asTurn(before), part]) : undefined
    if (before && opening) {
      merged.pop()
      run = [asTurn(before), part]
      read = [before, part]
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
      read.push(part)
      arc = longer
      continue
    }
    close()
    const last = merged.at(-1)
    // A straight run cut in pieces is one run.
    if (part.kind === 'straight' && last?.kind === 'straight' && continues(last, part)) {
      merged[merged.length - 1] = straightFrom(last.from, part.to)
    } else if (part.kind === 'turn') {
      run = [part]
      read = [part]
    } else merged.push(part)
  }
  close()
  return merged
}

/**
 * An arc read from turn pieces (`run`, as `read`), with any straight sliver at its ends that runs on square to the page
 * read as the run it is, unless the arc is a quarter turn: a sliver flattened by rounding completes a quarter turn cut
 * in pieces, but beside a bend of less than a quarter (a brief S's, say) a short straight run square to the page is a
 * run, and reading it as part of the bend would make the bend wider and longer than it is.
 */
function unslivered(arc: Stretch, run: readonly Stretch[], read: readonly Stretch[]): Stretch[] {
  if (arc.kind !== 'turn' || arc.quarter) return [arc]
  const isRun = (part: Stretch | undefined) => part?.kind === 'straight' && squareToPage(part.from, part.to)
  const head = isRun(read[0]) ? 1 : 0
  const tail = read.length > head + 1 && isRun(read.at(-1)) ? 1 : 0
  if (!head && !tail) return [arc]
  const inner = run.slice(head, run.length - tail)
  const bend = inner.length === 1 ? inner[0] : arcFrom(inner)
  if (!bend) return [arc]
  return [...read.slice(0, head), bend, ...read.slice(read.length - tail)]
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
