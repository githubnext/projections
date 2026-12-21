// A route carried with the cards it joins.
import type {Point} from './edge-arrows.js'
import type {Spline} from './splines.js'
import {carrySquare, squareRoute} from './routes/square.js'
import {cubicPoints, endsPoints, segmentPoints} from './constants.js'

/**
 * Moves a chain with its endpoints, so the route stays attached while its cards move. A square route (`squareRoute`)
 * moves run by run and is drawn again as the kit drew it (`carrySquare`), so it stays square; any other has each
 * control point follow the source and target displacement in proportion to its place along the chain.
 */
export function followEndpoints(points: Spline, source: Point, target: Point): Spline {
  if (!source.x && !source.y && !target.x && !target.y) return points
  const square = squareRoute(points)
  if (square) return carrySquare(square, source, target)
  // Each point's share is its distance along the control polygon, so a short stretch moves almost as one and keeps
  // its direction. With more than one segment, the first and last (the tail stub and the arrowhead's lead-in) move
  // wholly with their cards, so they keep their length and direction.
  const distances: number[] = []
  let travelled = 0
  for (const [index, point] of points.entries()) {
    const previous = points[index - 1]
    if (previous) travelled += Math.hypot(point.x - previous.x, point.y - previous.y)
    distances.push(travelled)
  }
  const ends = points.length >= endsPoints
  const first = ends ? (distances[segmentPoints] ?? 0) : 0
  const last = (ends ? distances.at(-cubicPoints) : distances.at(-1)) ?? 0
  const span = last - first || 1
  return points.map((point, index) => {
    const share = Math.max(0, Math.min(1, ((distances[index] ?? 0) - first) / span))
    return {x: point.x + source.x * (1 - share) + target.x * share, y: point.y + source.y * (1 - share) + target.y * share}
  })
}
