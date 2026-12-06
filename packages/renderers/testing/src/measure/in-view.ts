// Whether an entity's status shows where its name does (for the probe's `statusText`): text and boxes as clipped by the
// boxes around them that scroll or clip their overflow.
import {paintOf, visible, visuallyHidden} from './paint.js'

/** Whether a part, or anything around it up to `element`, is shown only to assistive technology (`sr-only`). */
export function hiddenWithin(part: Element, element: Element): boolean {
  for (let node: Element | null = part; node && node !== element; node = node.parentElement) {
    if (visuallyHidden(node, getComputedStyle(node))) return true
  }
  return visuallyHidden(element, getComputedStyle(element))
}

/**
 * How much of a box shows where it is, as a fraction: the box cut to every box from `from` out that clips or scrolls its
 * overflow (at that box's padding edge). The page's own scrolling is the reader's, so the viewport doesn't cut.
 */
function shownOf(box: DOMRect, from: Element | null): number {
  let [left, top, right, bottom] = [box.left, box.top, box.right, box.bottom]
  for (let node = from; node && node !== document.documentElement; node = node.parentElement) {
    const style = getComputedStyle(node)
    const outer = node.getBoundingClientRect()
    if (style.overflowX !== 'visible') {
      left = Math.max(left, outer.left + node.clientLeft)
      right = Math.min(right, outer.left + node.clientLeft + node.clientWidth)
    }
    if (style.overflowY !== 'visible') {
      top = Math.max(top, outer.top + node.clientTop)
      bottom = Math.min(bottom, outer.top + node.clientTop + node.clientHeight)
    }
  }
  const area = box.width * box.height
  return area > 0 ? (Math.max(0, right - left) * Math.max(0, bottom - top)) / area : 0
}

/** How much of a run of text shows where it is (`shownOf`): its own box, clipped by its element and those around it. */
function textShown(text: Text): number {
  const range = document.createRange()
  range.selectNodeContents(text)
  return shownOf(range.getBoundingClientRect(), text.parentElement)
}

/**
 * The text that names an entity: its first painted run of text outside its status parts and nested entities (a table
 * row's heading, a card's title, or text of the entity's own). A tooltip (`<title>`) or text only for assistive
 * technology isn't painted.
 */
function nameOf(element: Element, parts: readonly Element[]): Text | undefined {
  const walker = document.createTreeWalker(element, NodeFilter.SHOW_TEXT)
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    const holder = node.parentElement
    if (!(node instanceof Text) || !holder || node.data.trim() === '' || holder.closest('title, desc, style, script')) continue
    if (holder.closest('[data-entity-id]') !== element || parts.some(part => part.contains(holder))) continue
    if (!visible(holder) || hiddenWithin(holder, element)) continue
    return node
  }
  return undefined
}

/** A name this much in view shows whole: a hundredth less allows for edges that fall between pixels. */
const wholeInView = 0.99
/** A status this little in view shows none of itself: a hundredth allows for an edge pixel's antialiasing. */
const noneInView = 0.01

/**
 * An entity's status texts drawn out of view while its name is wholly in view: a row whose status column was pushed past
 * the edge of the box that scrolls it. An item only partly in view (a card at a canvas's edge) is the reader's to scroll.
 */
export function outOfViewStatus(element: Element, parts: readonly Element[]): string[] {
  const name = parts.length ? nameOf(element, parts) : undefined
  if (!name || textShown(name) < wholeInView) return []
  return parts.flatMap(part => {
    const text = paintOf(part).text
    return text !== '' && wordsShown(part) < noneInView ? [text] : []
  })
}

/**
 * How much of a status part's words show: the most of any of its painted text runs, each clipped by the boxes around it,
 * the part's own included, so an icon or padding in view doesn't count for words out of it.
 */
function wordsShown(part: Element): number {
  const walker = document.createTreeWalker(part, NodeFilter.SHOW_TEXT)
  let most = 0
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    const holder = node.parentElement
    if (!(node instanceof Text) || node.data.trim() === '' || !holder || !visible(holder) || hiddenWithin(holder, part)) continue
    most = Math.max(most, textShown(node))
  }
  return most
}

/**
 * How far the page and every box in it are scrolled, summed: two loads of one view whose items all sit the same distance
 * apart scrolled by it, not shifted.
 */
export function scrollOffset(): [number, number] {
  let [x, y] = [globalThis.scrollX, globalThis.scrollY]
  for (const element of document.querySelectorAll('*')) {
    if (element === document.scrollingElement) continue
    x += element.scrollLeft
    y += element.scrollTop
  }
  return [x, y]
}
