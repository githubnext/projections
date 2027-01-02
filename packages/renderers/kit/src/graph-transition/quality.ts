// How far a morphed route strays from a drafted one: kinks at its joins and slanted straight runs.
import type {Point} from '../edge-arrows.js'
import type {Spline} from '../splines.js'
import {inflections, largestTurn} from '../routes/turns.js'
import {squareRoute} from '../routes/square.js'
import {
  diagonalDegrees,
  halfTurnDegrees,
  pixelTolerance,
  layoutEpsilon,
  segmentPoints,
  smoothKinkDegrees,
  wiggleSlack,
} from '../constants.js'

/** The largest change of direction at a join between a route's stretches, in degrees (0 for a smooth route). */
export function largestKink(route: Spline): number {
  const unit = (from: Point, to: Point) => {
    const length = Math.hypot(to.x - from.x, to.y - from.y)
    return length < layoutEpsilon ? undefined : {x: (to.x - from.x) / length, y: (to.y - from.y) / length}
  }
  let worst = 0
  for (let index = segmentPoints; index + 1 < route.length; index += segmentPoints) {
    const joint = route[index]!
    const before = unit(route[index - 1]!, joint) ?? unit(route[index - 2]!, joint) ?? unit(route[index - segmentPoints]!, joint)
    const after = unit(joint, route[index + 1]!) ?? unit(joint, route[index + 2]!) ?? unit(joint, route[index + segmentPoints]!)
    if (!before || !after) continue
    worst = Math.max(worst, (Math.acos(Math.max(-1, Math.min(1, before.x * after.x + before.y * after.y))) * halfTurnDegrees) / Math.PI)
  }
  return worst
}

/**
 * The longest straight stretch that is neither along nor across the axis (by more than 3°): a drafted route has
 * none, but a morph between two differently shaped routes can slant one of their runs.
 */
export function longestDiagonal(route: Spline): number {
  const slant = Math.sin((diagonalDegrees * Math.PI) / halfTurnDegrees)
  let worst = 0
  for (let index = 0; index + segmentPoints < route.length; index += segmentPoints) {
    const [p0, p1, p2, p3] = [route[index]!, route[index + 1]!, route[index + 2]!, route[index + segmentPoints]!]
    const length = Math.hypot(p3.x - p0.x, p3.y - p0.y)
    if (length < pixelTolerance) continue
    const off = (point: Point) => Math.abs((point.x - p0.x) * (p3.y - p0.y) - (point.y - p0.y) * (p3.x - p0.x)) / length
    if (off(p1) > pixelTolerance || off(p2) > pixelTolerance) continue
    const dx = Math.abs(p3.x - p0.x) / length,
      dy = Math.abs(p3.y - p0.y) / length
    if (dx > slant && dy > slant) worst = Math.max(worst, length)
  }
  return worst
}

/**
 * How many runs of a square course (`squareRoute`'s corners) head back against `way`, the way its first run leaves:
 * runs along `way` that go the other way, as a route doubling back on itself does.
 */
function backwardRuns(corners: readonly Point[], way: Point): number {
  let count = 0
  for (const [index, to] of corners.entries()) {
    const from = corners[index - 1]
    if (from && (to.x - from.x) * way.x + (to.y - from.y) * way.y < -pixelTolerance) count++
  }
  return count
}

/** The unit way a square course's first run leaves its start, if it has one. */
function firstWay(corners: readonly Point[]): Point | undefined {
  const [start, next] = corners
  const length = start && next ? Math.hypot(next.x - start.x, next.y - start.y) : 0
  return start && next && length > layoutEpsilon ? {x: (next.x - start.x) / length, y: (next.y - start.y) / length} : undefined
}

/**
 * Whether a morph from `a` to `b` (`route`, its drawing at a mix, or undefined where it draws one clean S instead) wiggles
 * at any of `mixes`: turns back and forth more than either end does, turns more sharply, kinks at a join (unless
 * `kinks` is false), or slants a straight run longer. A frame drawn square between two square routes turns only in
 * quarter turns, so how sharply it turns says nothing (a detour out and back sums its two turns either way to a half
 * turn, however brief the bends it grows from): it turns too sharply when it doubles back, more of its runs heading
 * back against the way it leaves than either end's.
 */
export function morphWiggles(
  a: Spline,
  b: Spline,
  route: (mix: number) => Spline | undefined,
  mixes: readonly number[],
  {kinks = true}: {kinks?: boolean} = {},
): boolean {
  const allowed = Math.max(inflections(a), inflections(b))
  const turning = Math.max(largestTurn(a), largestTurn(b)) + wiggleSlack.degrees
  const slanted = Math.max(longestDiagonal(a), longestDiagonal(b)) + wiggleSlack.slant
  const [squareA, squareB] = [squareRoute(a), squareRoute(b)]
  const way = squareA && squareB ? firstWay(squareA.corners) : undefined
  const back = squareA && squareB && way ? Math.max(backwardRuns(squareA.corners, way), backwardRuns(squareB.corners, way)) : 0
  const sharp = (morph: Spline) => {
    const square = way ? squareRoute(morph) : undefined
    return square && way ? backwardRuns(square.corners, way) > back : largestTurn(morph) > turning
  }
  return mixes.some(mix => {
    const morph = route(mix)
    if (!morph) return false
    return (
      inflections(morph) > allowed || sharp(morph) || (kinks && largestKink(morph) > smoothKinkDegrees) || longestDiagonal(morph) > slanted
    )
  })
}
