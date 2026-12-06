// Lines an SVG shape draws, for the `unchecked-surfaces` check (probe call `surfaces`).
import {colorAlpha, effectiveOpacity, px} from '../paint.js'

/** Points sampled along a shape to tell whether it encloses any area. */
const samples = 16
/** How far, in user units, a sampled point may stray from a straight line through the others. */
const straightness = 0.5

/** Whether a shape's geometry lies on one straight line, so it fills no area and its fill paints nothing. */
function flat(element: SVGGeometryElement): boolean {
  let start: DOMPoint
  let points: DOMPoint[]
  try {
    const length = element.getTotalLength()
    if (!(length > 0)) return true
    start = element.getPointAtLength(0)
    points = Array.from({length: samples}, (_, index) => element.getPointAtLength((length * (index + 1)) / samples))
  } catch {
    return false
  }
  const distance = (point: DOMPoint) => Math.hypot(point.x - start.x, point.y - start.y)
  const end = points.reduce((far, point) => (distance(point) > distance(far) ? point : far), start)
  const span = distance(end)
  if (span === 0) return true
  return points.every(
    point => Math.abs((end.x - start.x) * (point.y - start.y) - (end.y - start.y) * (point.x - start.x)) / span <= straightness,
  )
}

/** Whether an SVG shape draws a visible open stroke: a line, not a filled or closed shape's outline. */
export function strokedLine(element: SVGGeometryElement): boolean {
  const style = getComputedStyle(element)
  if (style.stroke === 'none' || colorAlpha(style.stroke) <= 0.05 || Number(style.strokeOpacity) <= 0.01) return false
  if (px(style.strokeWidth) <= 0 || style.visibility === 'hidden' || effectiveOpacity(element) <= 0.01) return false
  // A straight line, whatever its fill: SVG fills shapes black by default, but one that encloses no area paints nothing.
  if (element.tagName.toLowerCase() === 'line' || flat(element)) return true
  if (style.fill !== 'none' && colorAlpha(style.fill) > 0.05) return false
  return !/z/iu.test(element.getAttribute('d') ?? '')
}
