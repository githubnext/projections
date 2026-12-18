// What a renderer draws against the stage's foot, where the host overlays its floating legend and summary
// (`stage-inset-bottom`): probe calls `footClear`, `scrollStage` and `footTarget`.
import type {FootClearMeasurement, FootTarget} from '../types.js'
import {frameSlack, roughPxQuoteScale} from '../constants.js'
import {describe, px, visible, visuallyHidden} from './paint.js'
import {isCard, stageFill} from './stage-insets.js'
import {stageInsetBottom, stagePadding, units} from './stage-frame.js'

/** What counts as content a renderer draws by its box: entities and a graph's own nodes. */
const contentSelector = '[data-entity-id], [data-graph-synthetic]'
/** A region a renderer marks as content (the kit's `ContentView`), which counts to the end of its content box. */
const regionSelector = '[data-projections-content]'

/** Whether an element is the document's scroller, whose overflow is the frame's own and clips nothing inside it. */
const isDocument = (element: Element) => element === document.documentElement || element === document.body

/**
 * The bottom of `box` as far as it shows: cut off where a box from `clipper` outwards that clips its overflow
 * vertically (not the document) ends, or `undefined` where one hides it wholly (a closed fold, an element scrolled out
 * of its panel). An element's box starts from its parent; a line of text's from the element holding it, which clips it.
 */
function shownBottom(clipper: Element | null, box: {top: number; bottom: number}): number | undefined {
  let bottom = box.bottom
  for (let parent = clipper; parent && !isDocument(parent); parent = parent.parentElement) {
    const {overflowY} = getComputedStyle(parent)
    if (overflowY === 'visible') continue
    bottom = Math.min(bottom, parent.getBoundingClientRect().bottom)
  }
  return bottom - box.top > frameSlack ? bottom : undefined
}

/**
 * The lowest of what `root` draws that shows: its entities, the content box of a region marked as content, the cards
 * on the stage (with `cards`) and its lines of text, leaving out `apart` (a fitted drawing measured on its own) and what
 * holds it. An outermost SVG counts only by what it draws, as its box holds the drawing's padding.
 */
function lowestContent(root: Element, cards: boolean, apart?: Element): {element: string; bottom: number} | undefined {
  const stage = cards ? stageFill() : ''
  const width = document.documentElement.clientWidth
  let lowest: {element: Element; bottom: number} | undefined
  const consider = (
    element: Element,
    clipper: Element | null,
    box: DOMRect | {top: number; bottom: number; width: number; height: number},
  ) => {
    if (box.width < 1 || box.height < 1) return
    const bottom = shownBottom(clipper, box)
    if (bottom !== undefined && bottom > (lowest?.bottom ?? -Infinity)) lowest = {element, bottom}
  }
  const shows = (element: Element) =>
    !element.closest('[data-projections-host-overlay]') && visible(element) && !visuallyHidden(element, getComputedStyle(element))
  const left = (element: Element) => apart !== undefined && (apart.contains(element) || element.contains(apart))
  for (const element of root.querySelectorAll('*')) {
    if (left(element)) continue
    const own = element.matches(contentSelector)
    const region = !own && element.matches(regionSelector)
    if (!own && !region && !cards) continue
    if (!shows(element)) continue
    const box = element.getBoundingClientRect()
    if (region) {
      // Its padding (a `ContentView` pads the stage) is room around the content, not content.
      const style = getComputedStyle(element)
      const end = box.bottom - px(style.paddingBottom) - px(style.borderBottomWidth)
      consider(element, element.parentElement, {top: box.top, bottom: end, width: box.width, height: end - box.top})
      continue
    }
    // A fill as wide as the frame is the stage's own field (or a band across it), not a card standing on it.
    const card =
      cards && !own && isCard(element, getComputedStyle(element), stage) && (box.left > frameSlack || box.right < width - frameSlack)
    if (own || card) consider(element, element.parentElement, box)
  }
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT)
  const range = document.createRange()
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    const parent = node.parentElement
    if (!parent || !node.textContent?.trim() || (apart?.contains(parent) ?? false) || !shows(parent)) continue
    range.selectNodeContents(node)
    consider(parent, parent, range.getBoundingClientRect())
  }
  if (!lowest) return undefined
  return {element: describe(lowest.element), bottom: Math.round(lowest.bottom * roughPxQuoteScale) / roughPxQuoteScale}
}

/** The lower of two measured ends, either of which may be missing. */
const lower = (a?: {element: string; bottom: number}, b?: {element: string; bottom: number}) => (b && (!a || b.bottom > a.bottom) ? b : a)

/**
 * Where what a renderer draws ends against the stage's foot (probe call `footClear`): the lowest content that shows,
 * CSS px from the frame's top, and the line above what the host overlays there (the frame's height less its
 * `stage-inset-bottom`). In a document, the content, cards and text it draws; in a renderer that centres a fitted
 * drawing (a zoomable canvas, `data-zoom`, or a kit root that fills its frame, `data-fill`), the drawing's entities and
 * text, with the canvas's zoom and whether it scrolls vertically, and what the document draws beside it (a notice
 * under a canvas).
 */
export function footClear(): FootClearMeasurement {
  const inset = stageInsetBottom()
  const line = innerHeight - inset
  const fitted = document.querySelector('[data-zoom], .pk[data-fill]')
  if (!fitted) {
    const lowest = lowestContent(document.body, true)
    return {inset, line, ...(lowest ? {lowest} : {})}
  }
  const canvas = fitted.matches('[data-zoom]') ? fitted : fitted.querySelector('[data-zoom]')
  const zoom = Number(canvas?.getAttribute('data-zoom'))
  const lowest = lower(lowestContent(fitted, false), lowestContent(document.body, true, fitted))
  return {
    inset,
    line,
    fitted: describe(fitted),
    ...(canvas
      ? {zoom: Number.isFinite(zoom) && zoom > 0 ? zoom : 1, scrolls: canvas.scrollHeight > canvas.clientHeight + frameSlack}
      : {}),
    ...(lowest ? {lowest} : {}),
  }
}

/** Scrolls the document and every zoomable canvas in it to their start or their end (probe call `scrollStage`). */
export function scrollStage(to: 'start' | 'end'): void {
  for (const scroller of [document.scrollingElement, ...document.querySelectorAll('[data-zoom]')]) {
    if (scroller) scroller.scrollTop = to === 'start' ? 0 : scroller.scrollHeight
  }
}

/**
 * The unit `foot-clear` selects (probe call `footTarget`): of the units that fit between the stage's top padding and
 * the line above its foot, the one that ends nearest below that line, under what the host overlays there or past the
 * frame's end; `null` when every unit ends clear of the foot, or none fits.
 */
export function footTarget(): FootTarget | null {
  const line = innerHeight - stageInsetBottom()
  const room = line - stagePadding().top
  let target: FootTarget | null = null
  for (const element of units()) {
    if (element.closest('[data-projections-host-overlay]') || !visible(element)) continue
    const id = element.getAttribute('data-entity-id')
    const box = element.getBoundingClientRect()
    if (id === null || box.height < 1 || box.height > room || box.bottom <= line + frameSlack) continue
    if (target === null || box.bottom < target.bottom) target = {id, bottom: Math.round(box.bottom)}
  }
  return target
}
