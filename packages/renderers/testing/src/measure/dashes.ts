// Dashed strokes and borders on anything not marked removed (probe call `dashes`).
import {ringFocusAttribute} from '@githubnext/projections-renderer-sdk/rings'
import type {UnremovedDash} from '../types.js'
import {familyHues, familyOf} from './accents/hues.js'
import {colorAlpha, describe, effectiveOpacity, px, visible} from './paint.js'
import {cssDashLength, paintedAlpha, percentScale, pxQuoteScale} from '../constants.js'
import {offSystem} from './off-system.js'

/** The longest dash that still reads as a dot, in CSS px: a dotted line may mean anything. */
export const dotted = 2
const sides = ['top', 'right', 'bottom', 'left'] as const

/** Whether an element is marked removed: it, or something around it, says so (`data-change`, a `removed` class). */
const markedRemoved = (element: Element) => !!element.closest('[data-change="removed"], .removed')

/** What a percentage of an SVG length is of: its viewport's diagonal over √2 (a percentage dash is of that). */
function percentBase(element: SVGElement): number {
  const svg = element.ownerSVGElement
  if (!svg) return 0
  const view = svg.viewBox.baseVal
  // Without a viewBox, its user units are its layout size's px, before any transform.
  const {width, height} = view.width > 0 && view.height > 0 ? view : {width: svg.clientWidth, height: svg.clientHeight}
  return Math.hypot(width, height) / Math.SQRT2
}

/**
 * How many CSS px one user unit of an SVG shape is drawn as, at most: the most its transform stretches any direction (1
 * for a non-scaling stroke). Its stroke's width is drawn at this scale.
 */
export function transformScale(element: SVGGeometryElement, style: CSSStyleDeclaration): number {
  if (style.getPropertyValue('vector-effect') === 'non-scaling-stroke') return 1
  const matrix = element.getScreenCTM()
  if (!matrix) return 1
  // The largest singular value of the transform's linear part.
  const {a, b, c, d} = matrix
  const sum = a * a + b * b + c * c + d * d
  const det = a * d - b * c
  return Math.sqrt((sum + Math.sqrt(Math.max(0, sum * sum - 2 * det * (2 * det)))) / 2)
}

/**
 * How many CSS px one unit of an SVG shape's dash pattern is drawn as, at most: its `transformScale`, times its length
 * over a declared `pathLength`.
 */
export function strokeScale(element: SVGGeometryElement, style: CSSStyleDeclaration): number {
  const declared = element.hasAttribute('pathLength') ? element.pathLength.baseVal : 0
  const calibration = declared > 0 ? element.getTotalLength() / declared : 1
  return calibration * transformScale(element, style)
}

/**
 * An SVG stroke's dash pattern in its own units, as one whole cycle: an odd list repeats, so it is doubled. Empty when
 * the stroke is solid.
 */
export function dashCycle(pattern: string, element: SVGElement): number[] {
  if (!pattern || pattern === 'none') return []
  const values = pattern
    .split(/[\s,]+/u)
    .filter(Boolean)
    .map(value => (value.endsWith('%') ? (Number.parseFloat(value) / percentScale) * percentBase(element) : px(value)))
  return values.length % 2 ? [...values, ...values] : values
}

/** The longest dash of an SVG stroke's pattern, in its own units, or 0 when it is solid. */
export function longestDash(pattern: string, element: SVGElement): number {
  return Math.max(0, ...dashCycle(pattern, element).filter((_, index) => index % 2 === 0))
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
    .filter(edge => edge.style === 'dashed' && edge.width > 0 && colorAlpha(edge.color) > paintedAlpha)
    .map(edge => ({property: edge.property, dash: cssDashLength * edge.width, color: edge.color}))
}

/**
 * Whether an element draws a focus ring, in `root` as it is now: a `:focus-visible` element, or the SDK's ring on an
 * element it marks, or on the edges of the unit with keyboard focus (which aren't focused themselves).
 */
export function focusRings(root: Element): (element: Element) => boolean {
  const active = root.ownerDocument.activeElement
  const focused = active?.matches(':focus-visible') ? (active.closest('[data-projections-unit]') ?? active) : undefined
  return element =>
    element.matches(':focus-visible') ||
    element.hasAttribute(ringFocusAttribute) ||
    (!!focused && element.hasAttribute('data-projections-edge') && focused.contains(element))
}

/**
 * Every dashed line or edge drawn on something not marked removed: an SVG stroke whose dashes are longer than 2px, or a
 * dashed border or outline (of an element or its `::before` or `::after`). Dashes mean removed; dots (dashes of 2px or
 * less) may mean anything. A line is marked removed when it, or something around it, carries `data-change="removed"` or
 * a `removed` class, or when it is drawn in the removed hue. Focus rings are exempt: a `:focus-visible` element's, and the
 * SDK's on the edges of the unit with keyboard focus; so are subtrees marked off the design system (`offSystem`).
 */
export function unremovedDashes(root: Element = document.body): UnremovedDash[] {
  const hues = familyHues()
  const found: UnremovedDash[] = []
  const removedHue = (color: string) => familyOf(color, hues) === 'removed'
  const focusRing = focusRings(root)
  const exempt = offSystem(root)
  for (const element of root.querySelectorAll('*')) {
    if (exempt(element) || markedRemoved(element) || focusRing(element)) continue
    const opacity = effectiveOpacity(element)
    if (opacity <= paintedAlpha) continue
    const style = getComputedStyle(element)
    if (element instanceof SVGGeometryElement) {
      if (!visible(element)) continue
      // Drawn length: a dot drawn larger is a dash.
      const dash = longestDash(style.strokeDasharray, element) * strokeScale(element, style)
      if (
        dash > dotted &&
        style.stroke !== 'none' &&
        px(style.strokeWidth) > 0 &&
        Number(style.strokeOpacity) > paintedAlpha &&
        colorAlpha(style.stroke) > paintedAlpha &&
        !removedHue(style.stroke)
      ) {
        found.push({element: describe(element), property: 'stroke', dash: Math.round(dash * pxQuoteScale) / pxQuoteScale})
      }
      continue
    }
    if (!(element instanceof HTMLElement) || !element.checkVisibility()) continue
    // A box with no size draws no edges of its own, but its pseudo-elements may.
    const box = element.getBoundingClientRect()
    const sized = box.width > 0 || box.height > 0
    for (const pseudo of ['', '::before', '::after'] as const) {
      const own = pseudo ? getComputedStyle(element, pseudo) : style
      if (!pseudo && !sized) continue
      if (pseudo && (own.content === 'none' || own.content === 'normal' || own.display === 'none')) continue
      if (own.visibility === 'hidden' || (pseudo && opacity * Number(own.opacity) <= paintedAlpha)) continue
      for (const edge of dashedEdges(own)) {
        if (removedHue(edge.color)) continue
        found.push({
          element: `${describe(element)}${pseudo}`,
          property: edge.property,
          dash: Math.round(edge.dash * pxQuoteScale) / pxQuoteScale,
        })
      }
    }
  }
  return found
}
