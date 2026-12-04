// What a renderer draws outside the kit's marked primitives (probe call `surfaces`): lines that aren't a marked route,
// and text on a band or label surface that no kit primitive draws, so the checks that read those markers can't see it.
import type {SurfaceReport, UncheckedSurface} from '../types.js'
import {colorAlpha, describe, effectiveOpacity, px, visuallyHidden} from './paint.js'
import {shown} from './craft/shared.js'

/** What the kit's primitives carry (`data-projections-surface`, and a route's `data-projections-route`). */
const marked = '[data-projections-surface], [data-projections-route]'
/** The element a renderer declares its reviewed exceptions on, as JSON from CSS selectors to reasons. */
const declared = '[data-projections-unchecked-surfaces]'
const unitSelector = '[data-entity-id], [data-projections-unit]'
/** Lines shorter than this in both directions, in CSS px, are an icon's or a swatch's, not an edge. */
const shortest = 24
/** The tallest a band or label surface is, in CSS px: anything taller is a panel. */
const tallest = 48
/** How far, in CSS px, a band's sides may fall short of its unit's inner sides. */
const reach = 1.5
/** Where nothing a renderer draws is: host chrome, and SVG definitions drawn only where something uses them. */
const elsewhere = '[data-projections-host-overlay], defs, clipPath, marker, mask, pattern, symbol'

interface Exception {
  selector: string
  reason: string
}

/** The renderer's declared exceptions, and the declarations that aren't a map of valid selectors to reasons. */
function exceptions(root: Element): {list: Exception[]; invalid: string[]} {
  const list: Exception[] = []
  const invalid: string[] = []
  for (const element of [root, ...root.querySelectorAll(declared)]) {
    const text = element.getAttribute('data-projections-unchecked-surfaces')
    if (text === null) continue
    let parsed: unknown
    try {
      parsed = JSON.parse(text)
    } catch {
      invalid.push(`${describe(element)}'s data-projections-unchecked-surfaces isn't JSON`)
      continue
    }
    if (typeof parsed !== 'object' || parsed === null || Array.isArray(parsed)) {
      invalid.push(`${describe(element)}'s data-projections-unchecked-surfaces isn't a map of selectors to reasons`)
      continue
    }
    for (const [selector, reason] of Object.entries(parsed)) {
      if (typeof reason !== 'string' || !reason.trim()) {
        invalid.push(`The exception ${selector} gives no reason`)
        continue
      }
      try {
        document.createDocumentFragment().querySelector(selector)
      } catch {
        invalid.push(`The exception ${selector} isn't a CSS selector`)
        continue
      }
      list.push({selector, reason})
    }
  }
  return {list, invalid}
}

/** Whether an SVG shape draws a visible open stroke: a line, not a filled or closed shape's outline. */
function strokedLine(element: SVGGeometryElement): boolean {
  const style = getComputedStyle(element)
  if (style.stroke === 'none' || colorAlpha(style.stroke) <= 0.05 || Number(style.strokeOpacity) <= 0.01) return false
  if (px(style.strokeWidth) <= 0 || style.visibility === 'hidden' || effectiveOpacity(element) <= 0.01) return false
  if (element.tagName.toLowerCase() === 'line') return true
  if (style.fill !== 'none' && colorAlpha(style.fill) > 0.05) return false
  return !/z/iu.test(element.getAttribute('d') ?? '')
}

/** Whether an HTML element paints a surface its text sits on: a background, or an edge above or below it. */
function paintsSurface(element: HTMLElement): boolean {
  const style = getComputedStyle(element)
  if (style.display === 'inline' || style.display === 'contents') return false
  if (colorAlpha(style.backgroundColor) > 0.05 || style.backgroundImage !== 'none') return true
  return (['top', 'bottom'] as const).some(
    side =>
      style.getPropertyValue(`border-${side}-style`) !== 'none' &&
      px(style.getPropertyValue(`border-${side}-width`)) > 0 &&
      colorAlpha(style.getPropertyValue(`border-${side}-color`)) > 0.05,
  )
}

/** The nearest element painting a surface around `element`, below its unit (or `root`). */
function surfaceOf(element: Element, stop: Element): HTMLElement | undefined {
  for (let node: Element | null = element; node && node !== stop; node = node.parentElement) {
    if (node instanceof HTMLElement && paintsSurface(node)) return node
  }
  return undefined
}

/** Whether a surface is a band across its unit: as wide as the unit inside its borders, at its top or bottom. */
function spansUnit(surface: Element, unit: Element): boolean {
  const box = unit.getBoundingClientRect()
  const style = getComputedStyle(unit)
  const band = surface.getBoundingClientRect()
  const [left, right] = [box.left + px(style.borderLeftWidth), box.right - px(style.borderRightWidth)]
  const [top, bottom] = [box.top + px(style.borderTopWidth), box.bottom - px(style.borderBottomWidth)]
  const across = Math.abs(band.left - left) <= reach && Math.abs(band.right - right) <= reach
  return across && (Math.abs(band.top - top) <= reach || Math.abs(band.bottom - bottom) <= reach)
}

/**
 * Edges, bands and labels a renderer draws outside the kit's marked primitives (`data-projections-surface`,
 * `data-projections-route`), so the checks that read those markers (`link-routes`, `status-bands`) can't see them:
 *
 * - an `edge`: an SVG `path`, `polyline` or `line` drawing a visible open stroke at least 24px long, outside a marked
 *   primitive (a card's or route's own lines are its primitive's);
 * - a `band`: text on a surface at most 48px tall (a background, or a rule above or below) spanning its unit's inner
 *   width at its top or bottom, outside a marked primitive;
 * - a `label`: text on any other such surface (a chip, pill or tab) that is neither in a marked primitive nor set in
 *   the kit's `pk-label`.
 *
 * What a renderer's declared exceptions (`data-projections-unchecked-surfaces`, from the kit's
 * `MountOptions.uncheckedSurfaces`) match is listed as exempt with its reason; malformed declarations are `invalid`.
 */
export function uncheckedSurfaces(root: Element = document.body): SurfaceReport {
  const {list, invalid} = exceptions(root)
  const unchecked: UncheckedSurface[] = []
  const exempt: SurfaceReport['exempt'] = []
  const seen = new Set<Element>()
  const report = (kind: UncheckedSurface['kind'], element: Element) => {
    if (seen.has(element)) return
    seen.add(element)
    const unit = element.closest(unitSelector)
    const entry: UncheckedSurface = {kind, element: describe(element), ...(unit && unit !== element ? {unit: describe(unit)} : {})}
    const exception = list.find(({selector}) => element.closest(selector))
    if (exception) exempt.push({...entry, selector: exception.selector, reason: exception.reason})
    else unchecked.push(entry)
  }
  for (const shape of root.querySelectorAll<SVGGeometryElement>('path, polyline, line')) {
    if (shape.closest(elsewhere) || shape.closest(marked) || !strokedLine(shape)) continue
    const box = shape.getBoundingClientRect()
    if (Math.max(box.width, box.height) < shortest) continue
    report('edge', shape.closest('[data-edge-key]') ?? shape)
  }
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT)
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    const parent = node.parentElement
    if (!parent || !node.textContent?.trim() || parent.closest('svg, script, style') || parent.closest(elsewhere)) continue
    if (parent.closest(marked) || parent.closest('.pk-label')) continue
    const unit = parent.closest(unitSelector)
    const surface = surfaceOf(parent, unit ?? root)
    if (!surface || seen.has(surface) || surface.offsetHeight > tallest || !shown(parent)) continue
    if (visuallyHidden(parent, getComputedStyle(parent))) continue
    report(unit && spansUnit(surface, unit) ? 'band' : 'label', surface)
  }
  return {unchecked, exempt, invalid}
}
