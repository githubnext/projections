// What lies beneath a paint, for the stacked-hue probe (`accents`): painted backgrounds and filled SVG shapes, and
// whether one shape holds another.
import type {AccentFamily} from '../../types.js'
import {opaqueAlpha, paintedAlpha, roundingSlack} from '../../constants.js'
import {colorAlpha, normalizeColors, px} from '../paint.js'
import {colorsIn, familyOf, isPainted} from './hues.js'

/** The positions that place a pseudo-element over its element's box rather than in its flow. */
const coveringPositions = new Set(['absolute', 'fixed'])

export const round = (element: Element) => element instanceof SVGCircleElement || element instanceof SVGEllipseElement

/**
 * Whether `inner` lies inside `outer`'s shape: its box, or for a circle or ellipse, the ellipse in its box (a round
 * `inner` by its own circle, so one packed against the edge still counts).
 */
export function inside(inner: DOMRect, outer: DOMRect, outerRound: boolean, innerRound: boolean): boolean {
  // A horizontal or vertical line has a box of no height or width.
  if (!(inner.width > 0 || inner.height > 0)) return false
  if (outerRound && innerRound) {
    const distance = Math.hypot(
      inner.left + inner.width / 2 - (outer.left + outer.width / 2),
      inner.top + inner.height / 2 - (outer.top + outer.height / 2),
    )
    return distance + Math.max(inner.width, inner.height) / 2 <= Math.min(outer.width, outer.height) / 2 + roundingSlack
  }
  if (!outerRound) {
    return (
      inner.left >= outer.left - roundingSlack &&
      inner.top >= outer.top - roundingSlack &&
      inner.right <= outer.right + roundingSlack &&
      inner.bottom <= outer.bottom + roundingSlack
    )
  }
  const [cx, cy, rx, ry] = [
    outer.left + outer.width / 2,
    outer.top + outer.height / 2,
    outer.width / 2 + roundingSlack,
    outer.height / 2 + roundingSlack,
  ]
  const corners: [number, number][] = [
    [inner.left, inner.top],
    [inner.right, inner.top],
    [inner.left, inner.bottom],
    [inner.right, inner.bottom],
  ]
  return corners.every(([x, y]) => ((x - cx) / rx) ** 2 + ((y - cy) / ry) ** 2 <= 1)
}

/** The background an HTML style paints, if any: its families (none for a neutral one), or undefined when it paints none. */
export function backgroundOf(style: CSSStyleDeclaration, categorical: boolean, hues: Map<AccentFamily, number>) {
  const colors = [
    ...(isPainted(style.backgroundColor) ? [style.backgroundColor] : []),
    ...(style.backgroundImage === 'none' ? [] : colorsIn(style.backgroundImage).filter(isPainted)),
  ]
  // A gradient whose every stop is transparent paints nothing, so the search goes on to what is beneath it.
  const clearImage =
    style.backgroundImage === 'none' || (style.backgroundImage.includes('gradient(') && !colorsIn(style.backgroundImage).some(isPainted))
  if (!colors.length && clearImage) return undefined
  const families = categorical ? [] : colors.map(color => familyOf(color, hues)).filter(family => family !== undefined)
  return {families: [...new Set(families)], property: isPainted(style.backgroundColor) ? 'background-color' : 'background-image'}
}

/**
 * Whether a `::before` or `::after` hides what its element painted beneath it: positioned at the element's padding box's
 * corner, at least its size, and opaque.
 */
export function covers(element: Element, style: CSSStyleDeclaration): boolean {
  if (!coveringPositions.has(style.position) || Number(style.opacity) < opaqueAlpha) return false
  if (colorAlpha(normalizeColors(style.backgroundColor)) < opaqueAlpha) return false
  const width = [style.width, style.paddingLeft, style.paddingRight, style.borderLeftWidth, style.borderRightWidth].map(px)
  const height = [style.height, style.paddingTop, style.paddingBottom, style.borderTopWidth, style.borderBottomWidth].map(px)
  const sum = (lengths: number[]) => lengths.reduce((total, length) => total + length, 0)
  return (
    px(style.top) <= roundingSlack &&
    px(style.left) <= roundingSlack &&
    sum(width) >= element.clientWidth - roundingSlack &&
    sum(height) >= element.clientHeight - roundingSlack
  )
}

/** Whether an SVG element fills a shape: a geometry element whose fill paints. */
export function svgFill(element: Element, style: CSSStyleDeclaration): boolean {
  if (!(element instanceof SVGGeometryElement) || element instanceof SVGLineElement || element instanceof SVGPolylineElement) return false
  return style.fill !== 'none' && isPainted(style.fill) && Number(style.fillOpacity) > paintedAlpha
}
