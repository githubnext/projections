// Where a layout's route crosses a boundary's outline: square to it, as a straight run is (see `keepsTo`).
import type {ArrowBox, Point} from '../../edge-arrows.js'
import {squareCrossingSlope} from '../../edge-arrows/constants.js'

/**
 * Whether a sampled route crosses a boundary's outline only square to it: where a step goes from outside to inside or
 * back, it runs across the side it passes (a side's direction moving it no more than `squareCrossingSlope` of the way).
 */
export function crossesSquare(samples: readonly Point[], boundary: ArrowBox): boolean {
  const inside = (point: Point) =>
    point.x > boundary.x && point.x < boundary.x + boundary.width && point.y > boundary.y && point.y < boundary.y + boundary.height
  for (const [index, b] of samples.entries()) {
    const a = samples[index - 1]
    if (!a || inside(a) === inside(b)) continue
    const dx = Math.abs(b.x - a.x),
      dy = Math.abs(b.y - a.y)
    // Through a left or right side, it runs across (x); through the top or bottom, down (y).
    const throughSide = [boundary.x, boundary.x + boundary.width].some(edge => (a.x - edge) * (b.x - edge) <= 0)
    if (throughSide ? dy > squareCrossingSlope * dx : dx > squareCrossingSlope * dy) return false
  }
  return true
}
