/*
 * A route morphed by its corners: where its runs would meet, moved and drawn afresh in every frame as the kit drew the
 * route at rest (`squareRoute`: `smoothRoute`'s clean S bends or `roundedSpline`'s quarter turns, each at most half of
 * each run it joins; see `drawBetween`), so a run shrinking through nothing as it changes direction straightens rather
 * than doubling back. Corners only one route has, in pairs, grow in place out of the run they jog from. Either end of
 * the move draws exactly that layout's route, and the frames next to it draw it the same way: no jog changes shape as
 * the move starts or lands.
 */
import type {Point} from '../edge-arrows.js'
import type {Spline} from '../splines.js'
import {lerpPoint} from '../padded-morph.js'
import {pointTravel} from '../morph-clearance.js'
import {drawBetween, squareRoute} from '../routes/square.js'
import {unit} from '../routes/course.js'
import {positionTolerance, routeRadius} from '../constants.js'
import type {RouteMorphing} from './route-pieces.js'

/** The axis a route's first run takes, from its first two corners. */
const firstAxis = ([start, next]: readonly Point[]) => (start && next && Math.abs(next.x - start.x) <= positionTolerance ? 'y' : 'x')

const runWay = (from: Point | undefined, to: Point | undefined) => (from && to ? unit(from, to) : undefined)

/**
 * Whether two courses leave their source and reach their target the same ways: each end run heading the same way in
 * both, so no frame between turns an end through its card from one face to the other.
 */
function sameFaces(a: readonly Point[], b: readonly Point[]): boolean {
  const ends = (corners: readonly Point[]) => {
    const back = corners.toReversed()
    return [runWay(corners[0], corners[1]), runWay(back[1], back[0])]
  }
  const [endsA, endsB] = [ends(a), ends(b)]
  return endsA.every((heading, index) => {
    const other = endsB[index]
    return !heading || !other || heading.x * other.x + heading.y * other.y > 0
  })
}

/** Where a stretch of corners only the longer course has sits along the run between its neighbours, 0 to 1. */
function shareAlong(corners: readonly Point[], from: Point, to: Point): number {
  const axis = Math.abs(to.x - from.x) >= Math.abs(to.y - from.y) ? 'x' : 'y'
  const span = to[axis] - from[axis]
  if (Math.abs(span) <= positionTolerance || !corners.length) return 1 / 2
  const middle = corners.reduce((sum, corner) => sum + corner[axis], 0) / corners.length
  return Math.min(1, Math.max(0, (middle - from[axis]) / span))
}

/**
 * Every morph from `a` to `b` that moves their corners (see `squareRoute`) and draws them afresh in every frame, one for
 * each way their corners line up. Corners only the one with more has, in pairs, grow in place: in the other they sit
 * as one point on the run between the corners either side, where the jog they make is along it, so the jog widens
 * out of the run rather than out of an end. Each frame between is drawn as the routes rest (`drawBetween`). None unless
 * both routes are square and leave and reach their cards by the same faces (a route that changes face is redrawn).
 * Runs alternate
 * axes in both, so each run of a frame lies between two corners that share its axis' coordinate: every frame is square.
 */
export function cornerMorphs(a: Spline, b: Spline): RouteMorphing[] {
  const [squareA, squareB] = [squareRoute(a), squareRoute(b)]
  if (!squareA || !squareB) return []
  const [cornersA, cornersB] = [squareA.corners, squareB.corners]
  const fromShorter = cornersA.length < cornersB.length
  const [short, long] = fromShorter ? [cornersA, cornersB] : [cornersB, cornersA]
  const extra = long.length - short.length
  // Turns alternate hands of axis, so a route gains or loses them in pairs; the first run keeps its axis either way.
  if (extra % 2 || firstAxis(short) !== firstAxis(long) || !sameFaces(cornersA, cornersB)) return []
  const found: RouteMorphing[] = []
  for (let head = 0; head <= extra; head += 2) {
    // The short route's inner corners line up with the long one's from `head`; its ends with the long one's ends.
    const paired = (index: number): Point | undefined => {
      if (index === 0) return short[0]
      if (index === long.length - 1) return short.at(-1)
      return index - head >= 1 && index - head < short.length - 1 ? short[index - head] : undefined
    }
    // Each corner of the long course in the short one: its own, or the point on the short run where its stretch grows.
    const counterparts = long.map((_, index) => paired(index))
    for (const [index, counterpart] of counterparts.entries()) {
      if (counterpart) continue
      let [lo, hi] = [index - 1, index + 1]
      while (lo > 0 && !paired(lo)) lo--
      while (hi < long.length - 1 && !paired(hi)) hi++
      const [from, to, near, far] = [paired(lo), paired(hi), long[lo], long[hi]]
      if (!from || !to || !near || !far) return []
      const share = shareAlong(long.slice(lo + 1, hi), near, far)
      counterparts[index] = lerpPoint(from, to, share)
    }
    const at = (mix: number) =>
      long.map((point, index) => {
        const other = counterparts[index] ?? point
        return fromShorter ? lerpPoint(other, point, mix) : lerpPoint(point, other, mix)
      })
    const [first, last] = [at(0), at(1)]
    // The corners move steadily; a turn's ends sit at most `routeRadius` from its corner, either side of the move.
    const travel = Math.max(0, ...first.map((point, index) => pointTravel(point, last[index] ?? point))) + 2 * routeRadius
    found.push({
      at: (mix: number) => {
        if (mix <= 0) return a
        // Drawn as both routes rest, or the one's drawing blended into the other's (its lead-in with it): the same
        // whichever way the move runs.
        return mix >= 1 ? b : drawBetween(squareA, squareB, at(mix), mix)
      },
      travel,
    })
  }
  return found
}
