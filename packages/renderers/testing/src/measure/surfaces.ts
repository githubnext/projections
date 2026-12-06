// What a renderer draws outside the kit's marked primitives (probe call `surfaces`): lines that aren't a marked route,
// and text on a band or label surface that no kit primitive draws, so the checks that read those markers can't see it.
import type {SurfaceReport, UncheckedSurface} from '../types.js'
import {colorAlpha, describe, px, visuallyHidden} from './paint.js'
import {shown} from './craft/shared.js'
import {exceptions} from './surfaces/exceptions.js'
import {strokedLine} from './surfaces/strokes.js'

/** What the kit's primitives carry (`data-projections-surface`, and a route's `data-projections-route`). */
const marked = '[data-projections-surface], [data-projections-route]'
/** Primitives whose every line is their own: a route's arrowheads and origin dots, a card's rules and glyphs. */
const drawsLines = '[data-projections-route], [data-projections-surface="route"], [data-projections-surface="card"]'
/** Primitives that hold what other code draws, so their mark doesn't cover the lines inside them. */
const holds = new Set(['group', 'table'])
const unitSelector = '[data-entity-id], [data-projections-unit]'
/** Lines shorter than this in both directions, in CSS px, are an icon's or a swatch's, not an edge. */
const shortest = 24
/** The tallest a band or label surface is, in CSS px: anything taller is a panel. */
const tallest = 48
/** How far, in CSS px, a band's sides may fall short of its unit's inner sides. */
const reach = 1.5
/** Where nothing a renderer draws is: host chrome, and SVG definitions drawn only where something uses them. */
const elsewhere = '[data-projections-host-overlay], defs, clipPath, marker, mask, pattern, symbol'

/** Whether an HTML element is a box painting a background. */
function paintsBackground(style: CSSStyleDeclaration): boolean {
  if (style.display === 'inline' || style.display === 'contents') return false
  return colorAlpha(style.backgroundColor) > 0.05 || style.backgroundImage !== 'none'
}

/** Whether an HTML element paints a surface its text sits on: a background, or an edge above or below it. */
function paintsSurface(element: HTMLElement): boolean {
  const style = getComputedStyle(element)
  if (style.display === 'inline' || style.display === 'contents') return false
  if (paintsBackground(style)) return true
  return (['top', 'bottom'] as const).some(
    side =>
      style.getPropertyValue(`border-${side}-style`) !== 'none' &&
      px(style.getPropertyValue(`border-${side}-width`)) > 0 &&
      colorAlpha(style.getPropertyValue(`border-${side}-color`)) > 0.05,
  )
}

/** The kit's change region (`changeMark`): the kit paints it, so it is no surface of the renderer's own. */
const changeRegion = '[data-change]'

/**
 * The nearest element painting a surface around `element`, below its unit (or `root`), or else the unit itself when
 * it is painted as a pill: a background of its own, not a row's rule. The kit's change regions are passed over.
 */
function surfaceOf(element: Element, unit: Element | null, root: Element): HTMLElement | undefined {
  for (let node: Element | null = element; node && node !== root; node = node.parentElement) {
    if (!(node instanceof HTMLElement) || node.matches(changeRegion)) {
      if (node === unit) return undefined
      continue
    }
    if (node === unit) return paintsBackground(getComputedStyle(node)) ? node : undefined
    if (paintsSurface(node)) return node
  }
  return undefined
}

/**
 * Whether a primitive draws a line: one inside a route or card, or whose nearest mark is the primitive's own (a band's
 * rule). A container's mark (`group`, `table`) doesn't cover the lines another part draws inside it.
 */
function primitiveLine(shape: Element): boolean {
  if (shape.closest(drawsLines)) return true
  const nearest = shape.closest(marked)
  return nearest !== null && !holds.has(nearest.getAttribute('data-projections-surface') ?? '')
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

/** Whether a surface is one of a list's rows: beside a sibling of its kind (its tag and first class), as a band isn't. */
function listRow(surface: Element): boolean {
  const kind = surface.classList[0]
  if (kind === undefined || !surface.parentElement) return false
  return [...surface.parentElement.children].some(
    sibling => sibling !== surface && sibling.tagName === surface.tagName && sibling.classList[0] === kind,
  )
}

/**
 * Edges, bands and labels a renderer draws outside the kit's marked primitives (`data-projections-surface`,
 * `data-projections-route`), so the checks that read those markers (`link-routes`, `status-bands`) can't see them:
 *
 * - an `edge`: an SVG `path`, `polyline` or `line` drawing a visible open stroke at least 24px long, outside a marked
 *   primitive (a card's or route's own lines are its primitive's);
 * - a `band`: text on a surface at most 48px tall (a background, or a rule above or below) spanning its unit's inner
 *   width at its top or bottom, outside a marked primitive, and not one of a list's rows (beside siblings of its kind);
 * - a `label`: text on any other such surface (a chip, pill or tab, or a unit painted as one: a background of its own,
 *   not a row's rule) that is neither in a marked primitive nor set in the kit's `pk-label`.
 *
 * The kit's change regions (`data-change`, from `changeMark`) are the kit's paint, so they count as no surface.
 *
 * A container's mark (`group`, `table`) doesn't cover the lines drawn inside it, and an exception matches an edge's
 * own strokes as well as the edge (`data-edge-key`) it is reported as.
 *
 * What a renderer's declared exceptions (`data-projections-unchecked-surfaces`, from the kit's
 * `MountOptions.uncheckedSurfaces`) match is listed as exempt with its reason; malformed declarations are `invalid`.
 */
export function uncheckedSurfaces(root: Element = document.body): SurfaceReport {
  const {list, invalid} = exceptions(root)
  const unchecked: UncheckedSurface[] = []
  const exempt: SurfaceReport['exempt'] = []
  // Reported once each, unchecked or exempt: an edge's strokes are reported as the edge, each matched on its own.
  const listed = new Set<Element>()
  const excused = new Set<Element>()
  const report = (kind: UncheckedSurface['kind'], element: Element, drawn: Element = element) => {
    const exception = list.find(({selector}) => drawn.closest(selector))
    const seen = exception ? excused : listed
    if (seen.has(element)) return
    seen.add(element)
    const unit = element.closest(unitSelector)
    const entry: UncheckedSurface = {kind, element: describe(element), ...(unit && unit !== element ? {unit: describe(unit)} : {})}
    if (exception) exempt.push({...entry, selector: exception.selector, reason: exception.reason})
    else unchecked.push(entry)
  }
  for (const shape of root.querySelectorAll<SVGGeometryElement>('path, polyline, line')) {
    if (shape.closest(elsewhere) || primitiveLine(shape) || !strokedLine(shape)) continue
    const box = shape.getBoundingClientRect()
    if (Math.max(box.width, box.height) < shortest) continue
    report('edge', shape.closest('[data-edge-key]') ?? shape, shape)
  }
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT)
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    const parent = node.parentElement
    if (!parent || !node.textContent?.trim() || parent.closest('svg, script, style') || parent.closest(elsewhere)) continue
    if (parent.closest(marked)) continue
    const unit = parent.closest(unitSelector)
    const surface = surfaceOf(parent, unit, root)
    if (!surface || listed.has(surface) || excused.has(surface) || surface.offsetHeight > tallest || !shown(parent)) continue
    if (visuallyHidden(parent, getComputedStyle(parent))) continue
    // A unit painted as a pill is a label, not its own band; `pk-label` marks a label's text, not a band's.
    const kind = unit && surface !== unit && spansUnit(surface, unit) && !listRow(surface) ? 'band' : 'label'
    if (kind === 'label' && parent.closest('.pk-label')) continue
    report(kind, surface)
  }
  return {unchecked, exempt, invalid}
}
