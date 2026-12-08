// What frames the stage: edges drawn along both sides of the frame, scrollers inside the document, and what a revealed
// item shows of itself (probe calls `stageFrame`, `revealTarget`, `scrollToEnd` and `revealed`).
import type {RevealedItem, StageFrameMeasurement} from '../types.js'
import {frameSlack, stagePaddingFallback} from '../constants.js'
import {colorAlpha, describe, visible} from './paint.js'

/** The stage padding this document resolves: the host's `stage-inset` (else the kit's default), and the top it overlays. */
function stagePadding(): {side: number; top: number} {
  const tokens = getComputedStyle(document.documentElement)
  const inset = Number.parseFloat(tokens.getPropertyValue('--projections-stage-inset'))
  const overlaid = Number.parseFloat(tokens.getPropertyValue('--projections-stage-inset-top'))
  const side = Number.isFinite(inset) && inset >= 0 ? inset : stagePaddingFallback
  return {side, top: Math.max(side, Number.isFinite(overlaid) ? overlaid : 0)}
}

/** Whether a border side is painted: a width, a drawn style and a color that shows. */
function borderShows(style: CSSStyleDeclaration, side: 'left' | 'right'): boolean {
  const width = Number.parseFloat(style.getPropertyValue(`border-${side}-width`))
  const line = style.getPropertyValue(`border-${side}-style`)
  return width > 0 && line !== 'none' && line !== 'hidden' && colorAlpha(style.getPropertyValue(`border-${side}-color`)) > 0
}

/** How far an outline reaches outside its element's box (negative when drawn inside it), or `undefined` with none. */
function outlineReach(style: CSSStyleDeclaration): number | undefined {
  const width = Number.parseFloat(style.outlineWidth)
  if (style.outlineStyle === 'none' || !(width > 0) || colorAlpha(style.outlineColor) <= 0) return undefined
  return Number.parseFloat(style.outlineOffset) + width
}

/**
 * The edge an element draws along both of its sides, as the horizontal span from the outside of its left edge to the
 * outside of its right one, or `undefined` when it draws none on one of them. A border draws on its box; an outline
 * where its offset puts it; a box shadow (a ring, or a frame's shadow) around the box.
 */
function sideEdges(style: CSSStyleDeclaration, box: DOMRect): {left: number; right: number; by: string} | undefined {
  if (borderShows(style, 'left') && borderShows(style, 'right')) return {left: box.left, right: box.right, by: 'border'}
  const reach = outlineReach(style)
  if (reach !== undefined) return {left: box.left - Math.max(0, reach), right: box.right + Math.max(0, reach), by: 'outline'}
  if (style.boxShadow !== 'none' && colorAlpha(style.boxShadow.replace(/\)\s.*$/u, ')')) > 0) {
    return {left: box.left, right: box.right, by: 'box shadow'}
  }
  return undefined
}

/** Whether an element is, or is inside, a zoomable canvas: it pans in its own scroller, as the stage-overflow check allows. */
const inZoomCanvas = (element: Element) => element.closest('[data-zoom]') !== null

/**
 * What frames this document's stage:
 * - `framing`: every visible element that draws an edge (a border, outline or box shadow) along both sides of the
 *   frame, closer to them than the stage padding: a box around the whole stage, inside the host's frame;
 * - `scrollers`: every visible element other than the document that scrolls vertically (its content taller than its
 *   box, under `overflow: auto` or `scroll`), outside a zoomable canvas: a scroller nested in the stage's own, the
 *   document.
 */
export function stageFrame(): StageFrameMeasurement {
  const {side} = stagePadding()
  const width = document.documentElement.clientWidth
  const reach = side - frameSlack
  const framing: string[] = []
  const scrollers: string[] = []
  for (const element of [document.documentElement, ...document.documentElement.querySelectorAll('*')]) {
    if (element instanceof SVGElement && !(element instanceof SVGSVGElement)) continue
    if (element !== document.documentElement && !visible(element)) continue
    const style = getComputedStyle(element)
    const box = element.getBoundingClientRect()
    const edges = sideEdges(style, box)
    if (edges && edges.left < reach && edges.right > width - reach && !element.parentElement?.closest('[data-zoom]')) {
      framing.push(
        `${describe(element)} (its ${edges.by}, ${Math.round(edges.left)}px and ${Math.round(width - edges.right)}px from the frame's sides)`,
      )
    }
    const scrollingElement = element === document.scrollingElement || element === document.documentElement || element === document.body
    const scrolls = style.overflowY === 'auto' || style.overflowY === 'scroll'
    if (!scrollingElement && scrolls && element.scrollHeight > element.clientHeight + frameSlack && !inZoomCanvas(element)) {
      scrollers.push(`${describe(element)} (${element.clientHeight}px tall, scrolling ${element.scrollHeight}px)`)
    }
  }
  return {framing, scrollers}
}

/** The outermost entity elements (units): an entity element not inside another, or one marked `data-projections-unit`. */
function units(): Element[] {
  return [...document.querySelectorAll('[data-entity-id]')].filter(
    element => element.hasAttribute('data-projections-unit') || !element.parentElement?.closest('[data-entity-id]'),
  )
}

/**
 * The tallest visible unit that is taller than the frame can show below its top padding, by its ID, or `null` when
 * every unit fits (or the document is a zoomable canvas, whose items are revealed inside it).
 */
export function revealTarget(): string | null {
  if (document.querySelector('[data-zoom]')) return null
  const room = innerHeight - stagePadding().top
  let tallest: {id: string; height: number} | null = null
  for (const element of units()) {
    if (!visible(element)) continue
    const {height} = element.getBoundingClientRect()
    const id = element.getAttribute('data-entity-id')
    if (id !== null && height > room && height > (tallest?.height ?? 0)) tallest = {id, height}
  }
  return tallest?.id ?? null
}

/** Scrolls the document to its end, so an item above it is out of view until revealed. */
export function scrollToEnd(): void {
  const scroller = document.scrollingElement
  if (scroller) scroller.scrollTop = scroller.scrollHeight
}

/** Where an item's first element starts in the frame, with the top the stage pads, once the host has revealed it. */
export function revealed(id: string): RevealedItem {
  const element = document.querySelector(`[data-entity-id="${CSS.escape(id)}"]`)
  return {top: element ? Math.round(element.getBoundingClientRect().top) : null, allowance: stagePadding().top}
}
