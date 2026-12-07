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

/** How much a box is drawn scaled from its layout along one axis: 1 when it has no laid-out size. */
const scaleOf = (drawn: number, laidOut: number) => (laidOut > 0 ? drawn / laidOut : 1)

/**
 * How much of a box shows where it is, as a fraction: the box cut to every box from `from` out that clips or scrolls its
 * overflow (at that box's padding edge). The page's own scrolling is the reader's, so the viewport doesn't cut.
 */
function shownOf(box: DOMRect, from: Element | null): number {
  let [left, top, right, bottom] = [box.left, box.top, box.right, box.bottom]
  for (let node = from; node && node !== document.documentElement; node = node.parentElement) {
    const style = getComputedStyle(node)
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
  return area > 0 ? (Math.max(0, right - left) * Math.max(0, bottom - top)) / area : 0
}

/** How much of a run of text shows where it is (`shownOf`): its own box, clipped by its element and those around it. */
function textShown(text: Text): number {
  const range = document.createRange()
  range.selectNodeContents(text)
  return shownOf(range.getBoundingClientRect(), text.parentElement)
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

/** A name this much in view shows whole: a hundredth less allows for edges that fall between pixels. */
const wholeInView = 0.99
/** A status this little in view shows none of itself: a hundredth allows for an edge pixel's antialiasing. */
const noneInView = 0.01

/**
 * An entity's status texts drawn out of view while its name is wholly in view: a row whose status column was pushed past
 * the edge of the box that scrolls it. An item only partly in view (a card at a canvas's edge) is the reader's to scroll.
 */
export function outOfViewStatus(element: Element, parts: readonly Element[]): string[] {
  const name = parts.length ? nameOf(element, parts) : []
  if (!name.length || name.some(run => textShown(run) < wholeInView)) return []
  return parts.flatMap(part => {
    const text = paintOf(part).text
    const shown = text === '' ? undefined : wordsShown(part)
    return shown !== undefined && shown < noneInView ? [text] : []
  })
}

/**
 * How much of a status part's words show: the most of any of its painted text runs, each clipped by the boxes around it,
 * the part's own included, so an icon or padding in view doesn't count for words out of it. Undefined when it has no
 * text run to measure, its words generated (`::before` content), which a range can't hold.
 */
function wordsShown(part: Element): number | undefined {
  const walker = document.createTreeWalker(part, NodeFilter.SHOW_TEXT)
  let most: number | undefined
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    const holder = node.parentElement
    if (!(node instanceof Text) || node.data.trim() === '' || !holder || !visible(holder) || hiddenWithin(holder, part)) continue
    most = Math.max(most ?? 0, textShown(node))
  }
  return most
}

/**
 * How far each shown entity is scrolled, as entries keyed as `entitySamples` keys it: the page's scroll and that of every box
 * around it, summed. Two loads of one view whose items moved by their own scroll were scrolled, not shifted; a box
 * scrolled beside an item doesn't move it.
 */
export function scrollOffsets(root: Element = document.body): [string, [number, number]][] {
  const seen = new Map<string, number>()
  // Entries, not an object: an ID such as `__proto__` stays a key of its own through every copy on the way to the check.
  const offsets: [string, [number, number]][] = []
  for (const element of root.querySelectorAll('[data-entity-id]')) {
    if (!visible(element)) continue
    const id = element.getAttribute('data-entity-id') ?? ''
    const count = seen.get(id) ?? 0
    seen.set(id, count + 1)
    let [x, y] = [globalThis.scrollX, globalThis.scrollY]
    for (let box = element.parentElement; box; box = box.parentElement) {
      if (box === document.scrollingElement) continue
      x += box.scrollLeft
      y += box.scrollTop
    }
    offsets.push([count ? `${id}#${count}` : id, [x, y]])
  }
  return offsets
}
