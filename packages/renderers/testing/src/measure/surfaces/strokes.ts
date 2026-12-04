// Lines an SVG shape draws, for the `unchecked-surfaces` check (probe call `surfaces`).
import {colorAlpha, effectiveOpacity, px} from '../paint.js'

/** Whether an SVG shape draws a visible open stroke: a line, not a filled or closed shape's outline. */
export function strokedLine(element: SVGGeometryElement): boolean {
  const style = getComputedStyle(element)
  if (style.stroke === 'none' || colorAlpha(style.stroke) <= 0.05 || Number(style.strokeOpacity) <= 0.01) return false
  if (px(style.strokeWidth) <= 0 || style.visibility === 'hidden' || effectiveOpacity(element) <= 0.01) return false
  if (element.tagName.toLowerCase() === 'line') return true
  if (style.fill !== 'none' && colorAlpha(style.fill) > 0.05) return false
  return !/z/iu.test(element.getAttribute('d') ?? '')
}
