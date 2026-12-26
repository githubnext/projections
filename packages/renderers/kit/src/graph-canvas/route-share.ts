// Where a point lies along a route, as a share of its length, and the point at a share: how a label's pill travels with
// its arrow while a move redraws it.
import type {Point} from '../edge-arrows.js'
import {sampleSpline, type Spline} from '../splines.js'

/** A route's samples and each one's distance along it from its start. */
function measured(route: Spline): {points: Point[]; at: number[]} {
  const points = sampleSpline(route)
  const at = [0]
  for (let index = 1; index < points.length; index++) {
    const [a, b] = [points[index - 1], points[index]]
    at.push((at[index - 1] ?? 0) + (a && b ? Math.hypot(b.x - a.x, b.y - a.y) : 0))
  }
  return {points, at}
}

/** How far along `route` the point nearest `point` lies, as a share of its length (0 at its start, 1 at its end). */
export function shareAlong(route: Spline, point: Point): number {
  const {points, at} = measured(route)
  const total = at.at(-1) ?? 0
  if (!total) return 0
  let [best, nearest] = [0, Number.POSITIVE_INFINITY]
  for (const [index, sample] of points.entries()) {
    const distance = Math.hypot(sample.x - point.x, sample.y - point.y)
    if (distance < nearest) [best, nearest] = [index, distance]
  }
  return (at[best] ?? 0) / total
}

/** The point `share` of the way along `route` by its length (`shareAlong`'s inverse). */
export function pointAlong(route: Spline, share: number): Point | undefined {
  const {points, at} = measured(route)
  const total = at.at(-1) ?? 0
  const goal = Math.min(1, Math.max(0, share)) * total
  for (let index = 1; index < points.length; index++) {
    const [a, b, from, to] = [points[index - 1], points[index], at[index - 1] ?? 0, at[index] ?? 0]
    if (a && b && goal <= to) {
      const part = to > from ? (goal - from) / (to - from) : 0
      return {x: a.x + (b.x - a.x) * part, y: a.y + (b.y - a.y) * part}
    }
  }
  return points.at(-1)
}
