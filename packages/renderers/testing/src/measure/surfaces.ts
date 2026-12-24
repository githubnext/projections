// What a renderer draws outside the kit's marked primitives (probe call `surfaces`): lines that aren't a marked route,
// and text on a band or label surface that no kit primitive draws, so the checks that read those markers can't see it.
import type {SurfaceReport, UncheckedSurface} from '../types.js'
import {describe, visuallyHidden} from './paint.js'
import {shown} from './craft/shared.js'
import {exceptions} from './surfaces/exceptions.js'
import {strokedLine} from './surfaces/strokes.js'
import {bandAcross, surfaceOf} from './surfaces/text.js'
import {surfaceEdgeShortest, surfaceTallest} from '../constants.js'
import {offSystem} from './off-system.js'

/** What the kit's primitives carry (`data-projections-surface`, and a route's `data-projections-route`). */
const marked = '[data-projections-surface], [data-projections-route]'
/** Primitives whose every line is their own: a route's arrowheads and origin dots, a card's rules and glyphs. */
const drawsLines = '[data-projections-route], [data-projections-surface="route"], [data-projections-surface="card"]'
/** Primitives that hold what other code draws, so their mark doesn't cover the lines inside them. */
const holds = new Set(['group', 'table'])
const unitSelector = '[data-entity-id], [data-projections-unit]'
/** Where nothing a renderer draws is: host chrome, and SVG definitions drawn only where something uses them. */
const elsewhere = '[data-projections-host-overlay], defs, clipPath, marker, mask, pattern, symbol'

/**
 * Whether a primitive draws a line: one inside a route or card, or whose nearest mark is the primitive's own (a band's
 * rule). A container's mark (`group`, `table`) doesn't cover the lines another part draws inside it.
 */
function primitiveLine(shape: Element): boolean {
  if (shape.closest(drawsLines)) return true
  const nearest = shape.closest(marked)
  return nearest !== null && !holds.has(nearest.getAttribute('data-projections-surface') ?? '')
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
 * A subtree marked off the design system (`offSystem`) draws with no primitives by design, so it is passed by.
 */
export function uncheckedSurfaces(root: Element = document.body): SurfaceReport {
  const {list, invalid} = exceptions(root)
  const offSystemNode = offSystem(root)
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
    if (shape.closest(elsewhere) || offSystemNode(shape) || primitiveLine(shape) || !strokedLine(shape)) continue
    const box = shape.getBoundingClientRect()
    if (Math.max(box.width, box.height) < surfaceEdgeShortest) continue
    report('edge', shape.closest('[data-edge-key]') ?? shape, shape)
  }
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT)
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    const parent = node.parentElement
    if (!parent || !node.textContent?.trim() || parent.closest('svg, script, style') || parent.closest(elsewhere)) continue
    if (offSystemNode(parent)) continue
    if (parent.closest(marked)) continue
    const unit = parent.closest(unitSelector)
    const surface = surfaceOf(parent, unit, root)
    if (!surface || listed.has(surface) || excused.has(surface) || surface.offsetHeight > surfaceTallest || !shown(parent)) continue
    if (visuallyHidden(parent, getComputedStyle(parent))) continue
    // A unit painted as a pill is a label, not its own band; `pk-label` marks a label's text, not a band's.
    const kind = unit && surface !== unit && bandAcross(surface, unit) ? 'band' : 'label'
    if (kind === 'label' && parent.closest('.pk-label')) continue
    report(kind, surface)
  }
  return {unchecked, exempt, invalid}
}
