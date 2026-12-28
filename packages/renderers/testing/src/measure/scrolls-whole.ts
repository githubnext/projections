// Whether an item the box that scrolls it cuts would fit there whole, so a reader scrolls to see it (for the probe's
// `statusText`, see `in-view.ts`).
import {scaleOf} from './ellipsis.js'

/** Whether a box scrolls its overflow either way (`auto` or `scroll`), which a reader can bring into view. */
const scrollsEitherWay = (style: CSSStyleDeclaration) =>
  [style.overflowX, style.overflowY].some(overflow => overflow === 'auto' || overflow === 'scroll')

/**
 * Whether the nearest box round `element` that scrolls cuts it at that box's padding edge, though the item would fit
 * there whole: the reader scrolls to see it all. An item wider or taller than the box (a table row whose status
 * column a box that scrolls across leaves out) can't be seen whole however it scrolls, so it isn't. A pixel of slack.
 */
export function scrollsWhole(element: Element): boolean {
  for (let node = element.parentElement; node && node !== document.documentElement; node = node.parentElement) {
    if (!scrollsEitherWay(getComputedStyle(node))) continue
    const outer = node.getBoundingClientRect()
    const [sx, sy] =
      node instanceof HTMLElement ? [scaleOf(outer.width, node.offsetWidth), scaleOf(outer.height, node.offsetHeight)] : [1, 1]
    const [left, top] = [outer.left + node.clientLeft * sx, outer.top + node.clientTop * sy]
    const [right, bottom] = [left + node.clientWidth * sx, top + node.clientHeight * sy]
    const box = element.getBoundingClientRect()
    const fits = box.width <= right - left + 1 && box.height <= bottom - top + 1
    const cut = box.left < left - 1 || box.top < top - 1 || box.right > right + 1 || box.bottom > bottom + 1
    return fits && cut
  }
  return false
}
