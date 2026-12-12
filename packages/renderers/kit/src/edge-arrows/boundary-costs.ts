// The boundaries rule as costs on the grid `routeAroundCards` searches: where a course may not go, what crossing an
// outline costs, and the lines a course may run on between boundaries.
import type {Point} from '../edge-arrows.js'
import {boundaryCornerClearance, type ArrowBoundary} from './boundaries.js'
import {boundaryGutter, outlineBesideCost, outlineCrossingCost, outlineNearGutters} from './constants.js'
import {inGap, type BoundaryGap} from './gaps.js'

/**
 * The grid lines boundaries add: a gutter either side of each outline, round each heading, and the middle of every
 * gap between two outlines, so a course between boundaries can run down the middle of the gap between them.
 */
export function boundaryLines(boundaries: readonly ArrowBoundary[], axis: 'x' | 'y'): number[] {
  const size = axis === 'x' ? 'width' : 'height'
  const sides = boundaries.flatMap(boundary => [boundary[axis], boundary[axis] + boundary[size]]).toSorted((a, b) => a - b)
  const middles = sides.slice(1).flatMap((side, index) => {
    const before = sides[index] ?? side
    return side - before > 2 * boundaryGutter ? [(before + side) / 2] : []
  })
  return [
    ...boundaries.flatMap(boundary => [
      boundary[axis] - boundaryGutter,
      boundary[axis] + boundaryGutter,
      boundary[axis] + boundary[size] - boundaryGutter,
      boundary[axis] + boundary[size] + boundaryGutter,
      ...(boundary.heading
        ? [boundary.heading[axis] - boundaryGutter, boundary.heading[axis] + boundary.heading[size] + boundaryGutter]
        : []),
    ]),
    ...middles,
  ]
}

/** How near an outline a course's run counts as near it (see `outlineBesideCost`). */
const boundaryNear = outlineNearGutters * boundaryGutter

/**
 * What a straight leg from `a` to `b` (horizontal or vertical) costs past the boundaries, or Infinity where it may not
 * go: through a heading, along an outline within the gutter, or across one near a corner. Crossing an outline costs
 * `outlineCrossingCost` and running near one `outlineBesideCost` a unit; a boundary that holds neither end (not in `own`) may not
 * be entered at all. A leg in one of `gaps` runs near neither of its sides: gap centring places it there (see
 * `gapLegCost`).
 */
export function boundaryLegCost(
  a: Point,
  b: Point,
  boundaries: readonly ArrowBoundary[],
  own: ReadonlySet<ArrowBoundary>,
  gaps: readonly BoundaryGap[] = [],
): number {
  const horizontal = a.y === b.y
  const [low, high] = horizontal ? [Math.min(a.x, b.x), Math.max(a.x, b.x)] : [Math.min(a.y, b.y), Math.max(a.y, b.y)]
  const at = horizontal ? a.y : a.x
  let cost = 0
  for (const boundary of boundaries) {
    const heading = boundary.heading
    if (heading) {
      const [h0, h1, a0, a1] = horizontal
        ? [heading.x, heading.x + heading.width, heading.y, heading.y + heading.height]
        : [heading.y, heading.y + heading.height, heading.x, heading.x + heading.width]
      if (at > a0 - boundaryGutter && at < a1 + boundaryGutter && high > h0 - boundaryGutter && low < h1 + boundaryGutter) return Infinity
    }
    const [s0, s1, c0, c1] = horizontal
      ? [boundary.x, boundary.x + boundary.width, boundary.y, boundary.y + boundary.height]
      : [boundary.y, boundary.y + boundary.height, boundary.x, boundary.x + boundary.width]
    // Along a side parallel to the leg.
    for (const side of [c0, c1]) {
      const overlap = Math.min(high, s1) - Math.max(low, s0)
      if (overlap <= 0) continue
      const distance = Math.abs(at - side)
      if (distance < boundaryGutter) return Infinity
      const placed = gaps.some(gap => (gap.low === side || gap.high === side) && inGap(a, b, gap) !== undefined)
      if (distance < boundaryNear && !placed) cost += overlap * outlineBesideCost
    }
    // Across the sides square to it.
    if (at <= c0 || at >= c1) continue
    for (const side of [s0, s1]) {
      // Half open, so a side at the grid point two legs share is crossed by one of them, once.
      if (side <= low || side > high) continue
      if (Math.min(at - c0, c1 - at) < boundaryCornerClearance) return Infinity
      cost += outlineCrossingCost
      const entering = horizontal ? (b.x - a.x) * (side === s0 ? 1 : -1) > 0 : (b.y - a.y) * (side === s0 ? 1 : -1) > 0
      // A boundary that holds neither end is never entered: a course goes round it (see `routeBoxEdge`, which routes as
      // without boundaries only when no such course exists).
      if (entering && !own.has(boundary)) return Infinity
    }
  }
  return cost
}
