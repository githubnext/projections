/*
 * A route morphed by its corners: where its runs would meet, moved and rounded afresh in every frame as the layout
 * rounds them (`roundedSpline`, each turn at most half of each run it joins), so a run shrinking through nothing as it
 * changes direction straightens rather than doubling back. Corners only one route has, in pairs, grow out of an end
 * (see `padded-morph.ts`). Either end of the move draws exactly that layout's route.
 */
import type {Point} from '../edge-arrows.js'
import {roundedSpline} from '../layout/geometry.js'
import {sampleSpline, type Spline} from '../splines.js'
import {grownPoint, lerpPoint} from '../padded-morph.js'
import {pointTravel} from '../morph-clearance.js'
import {cornerFidelity, morphSampleSpacing, positionTolerance, routeRadius} from '../constants.js'
import {piecesOf, type RouteMorphing} from './route-pieces.js'

/**
 * A route's corners, when it is runs along alternate axes joined by quarter turns: its start, the point each turn rounds
 * (where its two runs would meet) and its end. Undefined for any other route (an S between two runs along one axis, a
 * turn at an end).
 */
function cornersOf(route: Spline): Point[] | undefined {
  const pieces = piecesOf(route)
  const [start, end] = [route[0], route.at(-1)]
  if (!start || !end) return undefined
  const corners: Point[] = [start]
  for (const [index, piece] of pieces.entries()) {
    if (piece.kind !== 'turn') continue
    const [before, after] = [pieces[index - 1], pieces[index + 1]]
    const [enter, leave] = [piece.spline[0], piece.spline.at(-1)]
    if (!before || !after || !enter || !leave || before.kind === 'turn' || after.kind === 'turn' || before.kind === after.kind) {
      return undefined
    }
    corners.push(before.kind === 'y' ? {x: enter.x, y: leave.y} : {x: leave.x, y: enter.y})
  }
  corners.push(end)
  return corners
}

/** How far a point is from a polyline. */
function distanceTo(point: Point, polyline: readonly Point[]): number {
  let nearest = Infinity
  for (const [index, p] of polyline.entries()) {
    const q = polyline[index + 1]
    if (!q) break
    const [dx, dy] = [q.x - p.x, q.y - p.y]
    const length = dx * dx + dy * dy
    const t = length ? Math.max(0, Math.min(1, ((point.x - p.x) * dx + (point.y - p.y) * dy) / length)) : 0
    nearest = Math.min(nearest, Math.hypot(point.x - (p.x + dx * t), point.y - (p.y + dy * t)))
  }
  return nearest
}

/** Whether a spline draws, to within `cornerFidelity`, every point of another: so drawing one for the other never jumps. */
function draws(drawn: Spline, route: Spline): boolean {
  const course = sampleSpline(drawn, morphSampleSpacing)
  return sampleSpline(route, morphSampleSpacing).every(point => distanceTo(point, course) <= cornerFidelity)
}

/** The axis a route's first run takes, from its first two corners. */
const firstAxis = ([start, next]: readonly Point[]) => (start && next && Math.abs(next.x - start.x) <= positionTolerance ? 'y' : 'x')

/**
 * Every morph from `a` to `b` that moves their corners (see `cornersOf`) and rounds them afresh in every frame, one for
 * each way their corners line up: corners only the one with more has, in pairs, grow out of an end. None unless both
 * routes are such corners, drawn as `roundedSpline` draws them.
 */
export function cornerMorphs(a: Spline, b: Spline): RouteMorphing[] {
  const [cornersA, cornersB] = [cornersOf(a), cornersOf(b)]
  if (!cornersA || !cornersB || !draws(roundedSpline(cornersA), a) || !draws(roundedSpline(cornersB), b)) return []
  const fromShorter = cornersA.length < cornersB.length
  const [short, long] = fromShorter ? [cornersA, cornersB] : [cornersB, cornersA]
  const extra = long.length - short.length
  // Turns alternate hands of axis, so a route gains or loses them in pairs; the first run keeps its axis either way.
  if (extra % 2 || (short.length > 2 && firstAxis(short) !== firstAxis(long))) return []
  const [shortStart, shortEnd, longStart, longEnd] = [short[0], short.at(-1), long[0], long.at(-1)]
  if (!shortStart || !shortEnd || !longStart || !longEnd) return []
  const found: RouteMorphing[] = []
  for (let head = 0; head <= extra; head += 2) {
    // The short route's inner corners line up with the long one's from `head`; its ends with the long one's ends.
    const paired = (index: number): Point | undefined => {
      if (index === 0) return shortStart
      if (index === long.length - 1) return shortEnd
      return index - head >= 1 && index - head < short.length - 1 ? short[index - head] : undefined
    }
    const at = (mix: number) => {
      const [start, end] = [
        lerpPoint(cornersA[0] ?? shortStart, cornersB[0] ?? shortStart, mix),
        lerpPoint(cornersA.at(-1) ?? shortEnd, cornersB.at(-1) ?? shortEnd, mix),
      ]
      const share = fromShorter ? mix : 1 - mix
      return long.map((point, index) => {
        const other = paired(index)
        if (other) return fromShorter ? lerpPoint(other, point, mix) : lerpPoint(point, other, mix)
        return index <= head
          ? grownPoint(point, longStart, start, {x: share, y: share})
          : grownPoint(point, longEnd, end, {x: share, y: share})
      })
    }
    const [first, last] = [at(0), at(1)]
    // The corners move steadily; a turn's ends sit at most `routeRadius` from its corner, either side of the move.
    const travel = Math.max(0, ...first.map((point, index) => pointTravel(point, last[index] ?? point))) + 2 * routeRadius
    found.push({
      at: (mix: number) => {
        if (mix <= 0) return a
        return mix >= 1 ? b : roundedSpline(at(mix))
      },
      travel,
    })
  }
  return found
}
