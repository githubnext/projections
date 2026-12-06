// Text drawn where its boxes don't hold it: before the start of a box that cuts it with an ellipsis, and past its
// item's top or bottom.
import {describe} from './paint.js'
import {paddingBox, rounded, textTolerance, type Measured} from './text-geometry.js'

/**
 * How far text starts before the start of the box that cuts it with an ellipsis, which only ever hides a line's end:
 * text an inherited negative `text-indent` pulls back hides its first letters.
 */
function cutStart(text: Measured): {clipper: HTMLElement; amount: number} | undefined {
  for (let node: HTMLElement | null = text.block; node && node !== document.documentElement; node = node.parentElement) {
    const style = getComputedStyle(node)
    if (style.textOverflow !== 'ellipsis' || !['hidden', 'clip'].includes(style.overflowX)) continue
    const box = paddingBox(node, style)
    const before = Math.max(...text.fragments.map(fragment => box.left - fragment.left)) / text.scale
    return before > textTolerance ? {clipper: node, amount: before} : undefined
  }
  return undefined
}

/** Whether a box overlaps another item's: one neither inside the item nor holding it. */
function overItem(item: Element, box: {top: number; bottom: number; left: number; right: number}): boolean {
  return [...document.querySelectorAll('[data-entity-id]')].some(other => {
    if (other === item || other.contains(item) || item.contains(other)) return false
    const at = other.getBoundingClientRect()
    return at.width > 0 && at.height > 0 && box.left < at.right && box.right > at.left && box.top < at.bottom && box.bottom > at.top
  })
}

/**
 * How far an item's text is drawn past the top or bottom of the item (the nearest element with a `data-entity-id`),
 * over another item beside it: a row that keeps a fixed height while its text wraps onto more lines. Text hanging past
 * its item into room left for it (a status tab under a pill) draws over nothing and passes.
 */
function pastItem(text: Measured): {item: Element; amount: number; side: 'top' | 'bottom'} | undefined {
  const item = text.node.parentElement?.closest('[data-entity-id]')
  if (!item || item.closest('svg')) return undefined
  const box = item.getBoundingClientRect()
  let found: {item: Element; amount: number; side: 'top' | 'bottom'} | undefined
  for (const fragment of text.fragments) {
    const above = (box.top - fragment.top) / text.scale
    const below = (fragment.bottom - box.bottom) / text.scale
    const side = above >= below ? 'top' : 'bottom'
    const amount = Math.max(above, below)
    if (amount <= textTolerance || (found && found.amount >= amount)) continue
    // The part of the line outside the item (a DOMRect's sides are getters, so they are read one by one).
    const outside =
      side === 'top'
        ? {top: fragment.top, bottom: box.top, left: fragment.left, right: fragment.right}
        : {top: box.bottom, bottom: fragment.bottom, left: fragment.left, right: fragment.right}
    if (overItem(item, outside)) {
      found = {item, amount, side}
    }
  }
  return found
}

/** Notes, once per box, text drawn before the start of an ellipsis box and text drawn past its item's top or bottom. */
export function noteEdges(text: Measured, found: Map<string, string>): void {
  const start = cutStart(text)
  if (start && !found.has(describe(start.clipper))) {
    found.set(
      describe(start.clipper),
      `${describe(start.clipper)} hides the start of its text "${text.text}": it is drawn ${rounded(start.amount)}px before the box's start, where a box that cuts its text with an ellipsis hides it, so reset what pulls it back there (an inherited negative \`text-indent\`)`,
    )
  }
  const past = pastItem(text)
  if (past && !found.has(describe(past.item))) {
    found.set(
      describe(past.item),
      `${describe(past.item)}'s text "${text.text}" is drawn ${rounded(past.amount)}px past its ${past.side}, over what is beside it: let the item grow with its text`,
    )
  }
}
