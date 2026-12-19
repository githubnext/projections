// Whether an entity's status shows where its name does (for the probe's `statusText`): text and boxes as clipped by the
// boxes around them that scroll or clip their overflow.
import {visible, visuallyHidden} from './paint.js'
import {nameCoverage, wholeInView, noneInView} from '../constants.js'
import {endsInEllipsis, scrolls, scaleOf} from './ellipsis.js'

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

const unspaced = (text: string) => text.replaceAll(/\s+/gu, '')

/**
 * How much of `label` (its letters, spaces aside) a run of painted text draws: the length of every piece either side of
 * an ellipsis (`…`), found in the label in order, or 0 when one isn't.
 */
function coverage(drawn: string, label: string): number {
  let from = 0
  let covered = 0
  for (const piece of drawn.split('…').filter(Boolean)) {
    const at = label.indexOf(piece, from)
    if (at < 0) return 0
    from = at + piece.length
    covered += piece.length
  }
  return covered
}

/**
 * The runs that draw one of `labels`: of every unbroken sequence of the runs (`runs`, in document order) that draws
 * part of a label (`coverage`), the one that draws the most of it, when that is at least `nameCoverage` of it. A name
 * broken into segments (`BreakableText`), wrapped onto lines or cut short in an ellipsis is one sequence; a caption
 * or a subtitle beside it is another, however much of its text the label holds too.
 */
function labelRuns(runs: readonly Text[], labels: readonly string[]): Text[] {
  let best: {from: number; to: number; share: number} | undefined
  for (const label of labels.map(unspaced).filter(Boolean)) {
    for (let from = 0; from < runs.length; from++) {
      let drawn = ''
      for (const [offset, run] of runs.slice(from).entries()) {
        drawn += unspaced(run.data)
        const share = coverage(drawn, label) / label.length
        if (share === 0) break
        if (!best || share > best.share) best = {from, to: from + offset, share}
      }
    }
  }
  return best && best.share >= nameCoverage ? runs.slice(best.from, best.to + 1) : []
}

/**
 * The text that names an entity. Given its labels (`labels`, as the extraction writes them), the runs of its own
 * painted text that draw one (`labelRuns`): a graph card's title, not the kind caption drawn above it, which a card cut
 * at a canvas's edge may show whole. Else, or when none does, every painted run of the label its first painted run of
 * text is in (a table row's heading, a card's title, or text of the entity's own). Either way outside its status parts
 * and nested entities, so a name broken into segments (`BreakableText`) is measured whole. A tooltip (`<title>`) or
 * text only for assistive technology isn't painted.
 */
function nameOf(element: Element, parts: readonly Element[], labels: readonly string[]): Text[] {
  if (labels.length) {
    const own: Text[] = []
    const all = document.createTreeWalker(element, NodeFilter.SHOW_TEXT)
    for (let node = all.nextNode(); node; node = all.nextNode()) if (ownText(node, element, parts)) own.push(node)
    const named = labelRuns(own, labels)
    if (named.length) return named
  }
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
 * An entity's status texts drawn out of view while its name (`nameOf`, by its `labels`) is wholly in view: a row whose
 * status column was pushed past the edge of the box that scrolls it. An item only partly in view (a card at a canvas's edge) is the reader's to scroll.
 */
export function outOfViewStatus(element: Element, parts: readonly Element[], labels: readonly string[] = []): string[] {
  const name = parts.length ? nameOf(element, parts, labels) : []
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
