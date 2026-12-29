// Whether an item the boxes that scroll it cut would fit there whole, so a reader scrolls to see it (for the probe's
// `statusText`, see `in-view.ts`).
import {scaleOf} from './ellipsis.js'

/** Whether an overflow value lets the reader scroll (`auto` or `scroll`). */
const scrollable = (overflow: string) => overflow === 'auto' || overflow === 'scroll'

/**
 * Whether some box round `element` cuts it at that box's padding edge, and the reader can scroll to every such cut: on
 * each axis a box cuts it, that box, or one between it and the item (a canvas that scrolls inside a frame that clips),
 * scrolls and cuts it on that axis too, so has somewhere to scroll it, and the item would fit both whole there. A box
 * that would scroll but doesn't cut the item has nowhere to move it, so lends no room. Every box out to the page counts,
 * not only the nearest that scrolls: a card whose footer an outer canvas's foot cuts, inside a box that scrolls across
 * but doesn't cut it, is the reader's to scroll to. An item wider or taller than a box that cuts it (a table row whose
 * status column a box that scrolls across leaves out), or one cut on an axis no box out to the one that cuts it scrolls
 * (`overflow-x: hidden` beside `overflow-y: auto`, or a box that only clips inside a scroller), can't be seen whole
 * however it scrolls, so it isn't. A pixel of slack.
 */
export function scrollsWhole(element: Element): boolean {
  const box = element.getBoundingClientRect()
  // The widest and tallest box so far that scrolls the item on that axis, cutting it there: the room the reader can
  // scroll it into.
  let [roomAcross, roomDown] = [-Infinity, -Infinity]
  let cut = false
  for (let node = element.parentElement; node && node !== document.documentElement; node = node.parentElement) {
    const style = getComputedStyle(node)
    const [clipsAcross, clipsDown] = [style.overflowX !== 'visible', style.overflowY !== 'visible']
    if (!clipsAcross && !clipsDown) continue
    const outer = node.getBoundingClientRect()
    const [sx, sy] =
      node instanceof HTMLElement ? [scaleOf(outer.width, node.offsetWidth), scaleOf(outer.height, node.offsetHeight)] : [1, 1]
    const [left, top] = [outer.left + node.clientLeft * sx, outer.top + node.clientTop * sy]
    const [wide, tall] = [node.clientWidth * sx, node.clientHeight * sy]
    const cutAcross = clipsAcross && (box.left < left - 1 || box.right > left + wide + 1)
    const cutDown = clipsDown && (box.top < top - 1 || box.bottom > top + tall + 1)
    if (cutAcross && scrollable(style.overflowX)) roomAcross = Math.max(roomAcross, wide)
    if (cutDown && scrollable(style.overflowY)) roomDown = Math.max(roomDown, tall)
    if (cutAcross && box.width > Math.min(wide, roomAcross) + 1) return false
    if (cutDown && box.height > Math.min(tall, roomDown) + 1) return false
    cut ||= cutAcross || cutDown
  }
  return cut
}
