// Whether an entity's status shows where its name does (for the probe's `statusText`): text and boxes as clipped by the
// boxes around them that scroll or clip their overflow.
import {visible, visuallyHidden} from './paint.js'
import {wholeInView, noneInView, rectSlop} from '../constants.js'

/** Whether a part, or anything around it up to `element`, is shown only to assistive technology (`sr-only`). */
export function hiddenWithin(part: Element, element: Element): boolean {
  for (let node: Element | null = part; node && node !== element; node = node.parentElement) {
    if (visuallyHidden(node, getComputedStyle(node))) return true
  }
  return visuallyHidden(element, getComputedStyle(element))
}

/** Whether a box scrolls its overflow (`auto` or `scroll`), which a reader can bring into view. */
const scrolls = (style: CSSStyleDeclaration) => [style.overflowX, style.overflowY].some(value => value === 'auto' || value === 'scroll')

/** How much a box is drawn scaled from its layout along one axis: 1 when it has no laid-out size. */
const scaleOf = (drawn: number, laidOut: number) => (laidOut > 0 ? drawn / laidOut : 1)

/**
 * How much of a box shows where it is, as a fraction: the box cut to every box from `from` out that clips or scrolls its
 * overflow (at that box's padding edge). The page's own scrolling is the reader's, so the viewport doesn't cut.
 */
function shownOf(box: DOMRect, from: Element | null): number {
  const {area} = clippedOf(box, from)
  return area
}

/**
 * A box cut to every box from `from` out that clips or scrolls its overflow (`withinScroller`: up to the nearest that
 * scrolls): how much of its area shows, and how much of its width (`across`), counting only where any of its height
 * shows.
 */
function clippedOf(box: DOMRect, from: Element | null, withinScroller = false): {area: number; across: number} {
  let [left, top, right, bottom] = [box.left, box.top, box.right, box.bottom]
  for (let node = from; node && node !== document.documentElement; node = node.parentElement) {
    const style = getComputedStyle(node)
    // Up to the nearest box that scrolls, when asked: what it cuts, the reader scrolls to.
    if (withinScroller && scrolls(style)) break
    const outer = node.getBoundingClientRect()
    // Its padding edge as drawn: client sizes are its layout's, which a transform may scale.
    const [sx, sy] =
      node instanceof HTMLElement ? [scaleOf(outer.width, node.offsetWidth), scaleOf(outer.height, node.offsetHeight)] : [1, 1]
    if (style.overflowX !== 'visible') {
      left = Math.max(left, outer.left + node.clientLeft * sx)
      right = Math.min(right, outer.left + (node.clientLeft + node.clientWidth) * sx)
    }
    if (style.overflowY !== 'visible') {
      top = Math.max(top, outer.top + node.clientTop * sy)
      bottom = Math.min(bottom, outer.top + (node.clientTop + node.clientHeight) * sy)
    }
  }
  const area = box.width * box.height
  const [wide, tall] = [Math.max(0, right - left), Math.max(0, bottom - top)]
  return {area: area > 0 ? (wide * tall) / area : 0, across: box.width > 0 && tall > 0 ? wide / box.width : 0}
}

/** How much of a run of text shows where it is (`shownOf`): its own box, clipped by its element and those around it. */
function textShown(text: Text): number {
  const range = document.createRange()
  range.selectNodeContents(text)
  return shownOf(range.getBoundingClientRect(), text.parentElement)
}

/**
 * How much of a run of text's width its clipping boxes show (`clippedOf`): a word cut off at a side, not its line's room
 * above or below. Only boxes inside the nearest that scrolls count: what a scroller cuts, the reader scrolls to.
 */
function textShownAcross(text: Text): number {
  const range = document.createRange()
  range.selectNodeContents(text)
  return clippedOf(range.getBoundingClientRect(), text.parentElement, true).across
}

/** Whether a text node is painted text of the entity's own, outside its status parts and nested entities. */
function ownText(node: Node, element: Element, parts: readonly Element[]): node is Text {
  const holder = node.parentElement
  if (!(node instanceof Text) || !holder || node.data.trim() === '' || holder.closest('title, desc, style, script')) return false
  if (holder.closest('[data-entity-id]') !== element || parts.some(part => part.contains(holder))) return false
  return visible(holder) && !hiddenWithin(holder, element)
}

/**
 * The text that names an entity: every painted run of the label its first painted run of text is in (a table row's
 * heading, a card's title, or text of the entity's own), outside its status parts and nested entities, so a name broken
 * into segments (`BreakableText`) is measured whole. A tooltip (`<title>`) or text only for assistive technology isn't
 * painted.
 */
function nameOf(element: Element, parts: readonly Element[]): Text[] {
  const walker = document.createTreeWalker(element, NodeFilter.SHOW_TEXT)
  let first: Text | undefined
  for (let node = walker.nextNode(); node && !first; node = walker.nextNode()) if (ownText(node, element, parts)) first = node
  if (!first) return []
  // The label: the nearest box around the first run that isn't laid out inline.
  let label: Element = first.parentElement ?? element
  while (label !== element && getComputedStyle(label).display.startsWith('inline') && label.parentElement) label = label.parentElement
  const runs: Text[] = []
  const within = document.createTreeWalker(label, NodeFilter.SHOW_TEXT)
  for (let node = within.nextNode(); node; node = within.nextNode()) if (ownText(node, element, parts)) runs.push(node)
  return runs
}

/**
 * An entity's status texts drawn out of view while its name is wholly in view: a row whose status column was pushed past
 * the edge of the box that scrolls it. An item only partly in view (a card at a canvas's edge) is the reader's to scroll.
 */
export function outOfViewStatus(element: Element, parts: readonly Element[]): string[] {
  const name = parts.length ? nameOf(element, parts) : []
  if (!name.length || name.some(run => textShown(run) < wholeInView)) return []
  return parts.flatMap(hiddenWords)
}

/**
 * A status part's words cut off: each painted run of its text, clipped by the boxes around it, the part's own included,
 * so an icon or padding in view doesn't count for words out of it, nor one part's words for another's beside them
 * (`Renamed` in view, `Modified` past the edge of the status cell they share). A run is cut off when none of it shows,
 * or only part of its width does with no ellipsis to say so (`endsInEllipsis`): a word cut short in an ellipsis, its
 * whole in a tooltip, isn't, nor a line whose room above or below its letters is cut. Words only generated (`::before` content), which a range can't hold, are never cut off.
 */
function hiddenWords(part: Element): string[] {
  const walker = document.createTreeWalker(part, NodeFilter.SHOW_TEXT)
  const hidden: string[] = []
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    const holder = node.parentElement
    if (!(node instanceof Text) || node.data.trim() === '' || !holder || !visible(holder) || hiddenWithin(holder, part)) continue
    const cut = textShown(node) < noneInView || (textShownAcross(node) < wholeInView && !endsInEllipsis(node, holder))
    if (cut) hidden.push(node.data.trim())
  }
  return hidden
}

/** Displays whose box ellipsizes the text it cuts (`text-overflow` applies to block containers, not flex or grid). */
const ellipsizing = new Set(['block', 'inline-block', 'flow-root', 'list-item', '-webkit-box', 'table-cell'])

/**
 * Whether the box that cuts a run of text across (the first from `holder` out, inside the nearest that scrolls, whose
 * edge its box crosses) draws an ellipsis there: a block container that cuts its own text in an ellipsis
 * (`text-overflow: ellipsis`) and overflows, so the ellipsis shows. Neither a flex container, which clips its items
 * without one, nor an ellipsis box inside the box that cuts, counts.
 */
function endsInEllipsis(text: Text, holder: Element): boolean {
  const range = document.createRange()
  range.selectNodeContents(text)
  const rect = range.getBoundingClientRect()
  for (let node: Element | null = holder; node && node !== document.documentElement; node = node.parentElement) {
    const style = getComputedStyle(node)
    if (scrolls(style)) return false
    if (style.overflowX === 'visible') continue
    const box = node.getBoundingClientRect()
    const [inner, outer] = [box.left + node.clientLeft, box.left + node.clientLeft + node.clientWidth]
    if (rect.left >= inner - rectSlop && rect.right <= outer + rectSlop) continue
    return style.textOverflow === 'ellipsis' && ellipsizing.has(style.display) && node.scrollWidth > node.clientWidth
  }
  return false
}
