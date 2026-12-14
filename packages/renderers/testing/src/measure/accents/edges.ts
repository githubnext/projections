// The change hues an element's own edge is drawn in, all the way round it (probe call `paneMarks`).
import type {AccentFamily} from '../../types.js'
import {normalizeColors, px} from '../paint.js'
import {familyOf} from './hues.js'
import {accentBorderSides} from '../../constants.js'

/**
 * The hues an element's own edge is drawn in, all the way round: a border of one hue on every side it draws (three at
 * least, as a table's row leaves its left edge to its first cell), an inset or
 * outset shadow with no offset (a ring, as `pk-region` draws), or an SVG stroke. A shadow offset to one side (a stripe
 * along the leading edge) or one side's border is an accent beside the edge, not the edge.
 */
export function edgeHues(element: Element, style: CSSStyleDeclaration, hues: Map<AccentFamily, number>): AccentFamily[] {
  const found: (AccentFamily | undefined)[] = []
  if (element instanceof SVGGeometryElement) {
    if (style.stroke !== 'none' && px(style.strokeWidth) > 0) found.push(familyOf(style.stroke, hues))
    return found.filter(family => family !== undefined)
  }
  // The sides it draws: a row in a table may leave one to the cell beside it, as the kit's do.
  const sides = ['top', 'right', 'bottom', 'left']
    .filter(side => style.getPropertyValue(`border-${side}-style`) !== 'none' && px(style.getPropertyValue(`border-${side}-width`)) > 0)
    .map(side => familyOf(style.getPropertyValue(`border-${side}-color`), hues))
  if (sides.length >= accentBorderSides && sides[0] !== undefined && sides.every(side => side === sides[0])) found.push(sides[0])
  for (const shadow of style.boxShadow === 'none' ? [] : normalizeColors(style.boxShadow).split(/,(?![^(]*\))/u)) {
    const color = /rgba?\([^)]*\)|#[0-9a-f]{6,8}\b/iu.exec(shadow)?.[0] ?? ''
    const [x = 0, y = 0, , spread = 0] = shadow
      .replace(color, '')
      .split(/\s+/u)
      .filter(part => /^-?[\d.]+px$/u.test(part))
      .map(px)
    if (x === 0 && y === 0 && spread > 0) found.push(familyOf(color, hues))
  }
  return found.filter(family => family !== undefined)
}
