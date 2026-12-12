// Whether a word cut short at a side ends in an ellipsis that shows (for the probe's `statusText`).
import {rectSlop} from '../constants.js'

/** Whether a box scrolls its overflow (`auto` or `scroll`), which a reader can bring into view. */
export const scrolls = (style: CSSStyleDeclaration) =>
  [style.overflowX, style.overflowY].some(value => value === 'auto' || value === 'scroll')

/** How much a box is drawn scaled from its layout along one axis: 1 when it has no laid-out size. */
export const scaleOf = (drawn: number, laidOut: number) => (laidOut > 0 ? drawn / laidOut : 1)

/** Displays whose box ellipsizes the text it cuts (`text-overflow` applies to block containers, not flex or grid). */
const ellipsizing = new Set(['block', 'inline-block', 'flow-root', 'list-item', '-webkit-box', 'table-cell'])

/** A box's padding edges across, as drawn: its client sizes are its layout's, which a transform may scale. */
function paddingAcross(node: Element): {left: number; right: number} {
  const box = node.getBoundingClientRect()
  const scale = node instanceof HTMLElement ? scaleOf(box.width, node.offsetWidth) : 1
  const left = box.left + node.clientLeft * scale
  return {left, right: left + node.clientWidth * scale}
}

/**
 * Whether the box that cuts a run of text across (the first from `holder` out, inside the nearest that scrolls, whose
 * edge its box crosses) draws an ellipsis there that shows: a block container that cuts its own text in an ellipsis
 * (`text-overflow: ellipsis`) and overflows, whose end, where the ellipsis is drawn, no box further out (up to the
 * nearest that scrolls) clips away. Neither a flex container, which clips its items without one, nor an ellipsis box
 * inside the box that cuts, counts.
 */
export function endsInEllipsis(text: Text, holder: Element): boolean {
  const range = document.createRange()
  range.selectNodeContents(text)
  const rect = range.getBoundingClientRect()
  for (let node: Element | null = holder; node && node !== document.documentElement; node = node.parentElement) {
    const style = getComputedStyle(node)
    if (scrolls(style)) return false
    if (style.overflowX === 'visible') continue
    const {left, right} = paddingAcross(node)
    if (rect.left >= left - rectSlop && rect.right <= right + rectSlop) continue
    const ellipsized = style.textOverflow === 'ellipsis' && ellipsizing.has(style.display) && node.scrollWidth > node.clientWidth
    return ellipsized && ellipsisShows(node, right)
  }
  return false
}

/** Whether the end of `box` (`end`, where it draws its ellipsis) shows within every box around it that clips it. */
function ellipsisShows(box: Element, end: number): boolean {
  for (let node = box.parentElement; node && node !== document.documentElement; node = node.parentElement) {
    const style = getComputedStyle(node)
    if (scrolls(style)) return true
    if (style.overflowX === 'visible') continue
    const {left, right} = paddingAcross(node)
    if (end > right + rectSlop || end < left - rectSlop) return false
  }
  return true
}
