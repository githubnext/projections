// Painted boxes centred in a bar, chip or button off whole pixels (probe call `pixels`).
import type {OffPixelChild} from '../types.js'
import {innerEdges} from './labels.js'
import {colorAlpha, describe, effectiveOpacity, px} from './paint.js'
import {centeredLeast, noLength, paintedAlpha, pxQuoteScale, wholePixelLargest, wholePixelSlack, widestGap} from '../constants.js'
import {offSystem} from './off-system.js'

const whole = (value: number) => Math.abs(value - Math.round(value)) <= wholePixelSlack

const replaced = 'img, canvas, video, iframe'

/**
 * Whether an HTML element paints, seen (its own and its ancestors' opacity): a background (an icon's mask over its color
 * included), a visible border, or replaced content, which is a box even when it's inline.
 */
function painted(element: Element): boolean {
  if (!(element instanceof HTMLElement)) return false
  const style = getComputedStyle(element)
  const boxless = ['none', 'contents'].includes(style.display) || (style.display === 'inline' && !element.matches(replaced))
  if (style.visibility === 'hidden' || boxless || effectiveOpacity(element) <= paintedAlpha) return false
  if (colorAlpha(style.backgroundColor) > paintedAlpha || style.backgroundImage !== 'none' || element.matches(replaced)) return true
  return ['top', 'right', 'bottom', 'left'].some(
    side =>
      style.getPropertyValue(`border-${side}-style`) !== 'none' &&
      px(style.getPropertyValue(`border-${side}-width`)) > 0 &&
      colorAlpha(style.getPropertyValue(`border-${side}-color`)) > paintedAlpha,
  )
}

/**
 * A surface's inner left and right: inside its borders, or in a table that collapses them, inside half of each rule
 * it shares with the cell beside it (the wider of the two cells' borders there).
 */
function innerSides(surface: HTMLElement, box: DOMRect): {left: number; right: number} {
  const style = getComputedStyle(surface)
  const [left, right] = [px(style.borderLeftWidth), px(style.borderRightWidth)]
  const table = surface.closest('table')
  if (!(surface instanceof HTMLTableCellElement) || !table || getComputedStyle(table).borderCollapse !== 'collapse') {
    return {left: box.left + left, right: box.right - right}
  }
  const beside = (cell: Element | null, side: 'Left' | 'Right') =>
    cell instanceof HTMLTableCellElement ? px(getComputedStyle(cell)[`border${side}Width`]) : 0
  return {
    left: box.left + Math.max(left, beside(surface.previousElementSibling, 'Right')) / 2,
    right: box.right - Math.max(right, beside(surface.nextElementSibling, 'Left')) / 2,
  }
}

/**
 * The gaps either side of a child centred in a box along one axis, or none when it isn't centred there: equal gaps, or,
 * in a table cell (`inCell`), a pixel apart, as a cell centres an odd leftover. Anything else is laid out: padding, or
 * a taller neighbour beside a box at the start (flex and grid centre an odd leftover at equal half pixels).
 */
function centeredGaps(before: number, after: number, room: number, inCell: boolean): [number, number] | undefined {
  if (room > wholePixelLargest || before <= noLength || after <= noLength || before > widestGap || after > widestGap) return undefined
  const apart = Math.abs(before - after)
  return apart <= wholePixelSlack || (inCell && Math.abs(apart - 1) <= wholePixelSlack) ? [before, after] : undefined
}

/** Whether `holder`, or a box between it and `child`, is a table cell. */
function cellBetween(child: Element, holder: Element): boolean {
  for (let box: Element | null = child.parentElement; box; box = box === holder ? null : box.parentElement) {
    if (getComputedStyle(box).display === 'table-cell') return true
  }
  return false
}

/** How much the transforms on it and above it scale an element as drawn, across and down. */
function scaleOf(element: Element): {x: number; y: number} {
  let x = 1
  let y = 1
  for (let node: Element | null = element; node; node = node.parentElement) {
    const transform = getComputedStyle(node).transform
    if (!transform || transform === 'none') continue
    const matrix = new DOMMatrixReadOnly(transform)
    x *= Math.hypot(matrix.a, matrix.b)
    y *= Math.hypot(matrix.c, matrix.d)
  }
  return {x, y}
}

/**
 * Every painted box (an icon, a pill, a mark) centred in the bar, chip or button that holds it (its nearest painted
 * ancestor, at most 48px across that way, with at most 16px either side) whose gaps either side aren't equal and whole:
 * a half pixel either side, or one more on one side than the other, which snapping to device pixels makes uneven. A box
 * centres on whole pixels when the room around it is whole and even: whole line boxes (the kit's `pk-label`) and
 * even icons. Gaps are in the holder's own CSS pixels, so a drawing scaled to fit is held to the layout it scales. A
 * box in a subtree marked off the design system (`offSystem`) is passed by.
 */
export function offPixelChildren(root: Element = document.body): OffPixelChild[] {
  const found: OffPixelChild[] = []
  const exempt = offSystem(root)
  for (const child of root.querySelectorAll('*')) {
    if (exempt(child) || !painted(child)) continue
    let holder = child.parentElement
    while (holder && holder !== root && !painted(holder)) holder = holder.parentElement
    if (!holder || holder === root) continue
    const inner = child.getBoundingClientRect()
    const outer = holder.getBoundingClientRect()
    if (inner.width < centeredLeast || inner.height < centeredLeast) continue
    const edges = innerEdges(holder, outer)
    const {left, right} = innerSides(holder, outer)
    const inCell = cellBetween(child, holder)
    // In the holder's own CSS pixels: a drawing scaled to fit (a zoomed canvas) can't land on whole pixels, so its
    // scale is taken out, and the holder's borders (in its own pixels) are taken off after it.
    const {x: scaleX, y: scaleY} = scaleOf(holder)
    const gaps = [
      [
        'vertical',
        centeredGaps(
          (inner.top - outer.top) / scaleY - (edges.top - outer.top),
          (outer.bottom - inner.bottom) / scaleY - (outer.bottom - edges.bottom),
          outer.height / scaleY,
          inCell,
        ),
      ],
      [
        'horizontal',
        centeredGaps(
          (inner.left - outer.left) / scaleX - (left - outer.left),
          (outer.right - inner.right) / scaleX - (outer.right - right),
          outer.width / scaleX,
          inCell,
        ),
      ],
    ] as const
    for (const [axis, around] of gaps) {
      if (!around || (whole(around[0]) && whole(around[1]) && Math.abs(around[0] - around[1]) <= wholePixelSlack)) continue
      const round = (gap: number) => Math.round(gap * pxQuoteScale) / pxQuoteScale
      found.push({element: describe(child), holder: describe(holder), axis, before: round(around[0]), after: round(around[1])})
    }
  }
  return found
}
