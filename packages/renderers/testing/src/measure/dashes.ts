// Dashed strokes and borders on anything not marked removed (probe call `dashes`).
import type {UnremovedDash} from '../types.js'
import {familyHues, familyOf} from './accents/hues.js'
import {colorAlpha, describe, effectiveOpacity, px, visible} from './paint.js'

/** The longest dash that still reads as a dot, in CSS px: a dotted line may mean anything. */
const dotted = 2
const sides = ['top', 'right', 'bottom', 'left'] as const

/** Whether an element is marked removed: it, or something around it, says so (`data-change`, a `removed` class). */
const markedRemoved = (element: Element) => !!element.closest('[data-change="removed"], .removed')

/** The longest dash of an SVG stroke's pattern, in CSS px, or 0 when it is solid. */
function longestDash(pattern: string): number {
  if (!pattern || pattern === 'none') return 0
  const values = pattern
    .split(/[\s,]+/u)
    .filter(Boolean)
    .map(px)
  // An odd list repeats, so its dashes are every other value of it doubled.
  const doubled = values.length % 2 ? [...values, ...values] : values
  return Math.max(0, ...doubled.filter((_, index) => index % 2 === 0))
}

/** The dashed borders and outline a box (or its pseudo-element) draws, each with its dash (about three widths). */
function dashedEdges(style: CSSStyleDeclaration): {property: string; dash: number; color: string}[] {
  const edges = sides
    .map(side => ({
      property: `border-${side}`,
      style: style.getPropertyValue(`border-${side}-style`),
      width: px(style.getPropertyValue(`border-${side}-width`)),
      color: style.getPropertyValue(`border-${side}-color`),
    }))
    .concat({property: 'outline', style: style.outlineStyle, width: px(style.outlineWidth), color: style.outlineColor})
  return edges
    .filter(edge => edge.style === 'dashed' && edge.width > 0 && colorAlpha(edge.color) > 0.01)
    .map(edge => ({property: edge.property, dash: 3 * edge.width, color: edge.color}))
}

/**
 * Every dashed line or edge drawn on something not marked removed: an SVG stroke whose dashes are longer than 2px, or a
 * dashed border or outline (of an element or its `::before` or `::after`). Dashes mean removed; dots (dashes of 2px or
 * less) may mean anything. A line is marked removed when it, or something around it, carries `data-change="removed"` or
 * a `removed` class, or when it is drawn in the removed hue. Focus rings (`:focus-visible`) are exempt.
 */
export function unremovedDashes(root: Element = document.body): UnremovedDash[] {
  const hues = familyHues()
  const found: UnremovedDash[] = []
  const removedHue = (color: string) => familyOf(color, hues) === 'removed'
  for (const element of root.querySelectorAll('*')) {
    if (markedRemoved(element) || element.matches(':focus-visible') || !visible(element) || effectiveOpacity(element) <= 0.01) continue
    const style = getComputedStyle(element)
    if (element instanceof SVGGeometryElement) {
      const dash = longestDash(style.strokeDasharray)
      if (
        dash > dotted &&
        style.stroke !== 'none' &&
        px(style.strokeWidth) > 0 &&
        Number(style.strokeOpacity) > 0.01 &&
        colorAlpha(style.stroke) > 0.01 &&
        !removedHue(style.stroke)
      ) {
        found.push({element: describe(element), property: 'stroke', dash: Math.round(dash * 100) / 100})
      }
      continue
    }
    if (!(element instanceof HTMLElement)) continue
    for (const pseudo of ['', '::before', '::after'] as const) {
      const own = pseudo ? getComputedStyle(element, pseudo) : style
      if (pseudo && own.content === 'none') continue
      for (const edge of dashedEdges(own)) {
        if (removedHue(edge.color)) continue
        found.push({element: `${describe(element)}${pseudo}`, property: edge.property, dash: Math.round(edge.dash * 100) / 100})
      }
    }
  }
  return found
}
