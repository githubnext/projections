// The kit's `ValueList` separators alone on a line (part of the probe call `textBreaks`).
import type {WordBreak} from '../types.js'
import {overflowSlack, separatorContext} from '../constants.js'
import {describe, visible} from './paint.js'

/**
 * The kit's `ValueList` separators drawn away from the value before them: on a line of their own, below the value's
 * last line, whatever that value ends in (`fn(args)|,`, `References| ·`); or on that line but set apart from its last
 * character by more than the separator's own font size (`apart`), as after a box as wide as the line that the value
 * wraps in.
 */
export function loneSeparators(root: Element, textNodes: (element: Element) => Text[]): WordBreak[] {
  const range = document.createRange()
  return [...root.querySelectorAll('.pk-value-separator')].flatMap(mark => {
    // Its item: the list item it ends, or, drawn inside a word set whole, the one that word is in.
    const item = mark.closest('.pk-value-item') ?? mark.parentElement
    if (!item || !visible(mark)) return []
    // Text that is drawn: a hidden part (`display: none`) has no box to end the value on.
    const shown = textNodes(item).filter(
      node => !mark.contains(node) && node.data.trim() !== '' && node.parentElement !== null && visible(node.parentElement),
    )
    const last = shown.at(-1)
    if (!last) return []
    const end = last.data.trimEnd().length
    range.setStart(last, end - 1)
    range.setEnd(last, end)
    const before = range.getBoundingClientRect()
    const own = mark.getBoundingClientRect()
    const text = shown.map(node => node.data).join('')
    const at = {element: describe(item), text: `${text.trimEnd().slice(-separatorContext)}|${mark.textContent}`}
    if (own.top > before.top + before.height / 2) return [at]
    // The value's last character, or, where a box cuts the value short (an ellipsis), that box's edge on its side: its
    // hidden characters have no place.
    let [valueStart, valueEnd] = [before.left, before.right]
    for (let box = last.parentElement; box && box !== item; box = box.parentElement) {
      if (getComputedStyle(box).overflowX !== 'visible' && box.scrollWidth > box.clientWidth + overflowSlack) {
        const {left, right} = box.getBoundingClientRect()
        // Both ends at the cut: the hidden characters may be drawn past it (Blink) or within it (WebKit).
        if (getComputedStyle(box).direction === 'rtl') [valueStart, valueEnd] = [left, Math.max(valueEnd, left)]
        else [valueStart, valueEnd] = [Math.min(valueStart, right), right]
        break
      }
    }
    // The space between the two, on either side (a list right to left puts the separator on the left), in the item's
    // own CSS pixels, as its font size is: a list drawn scaled down keeps its gap's proportion to its text.
    const scale = item instanceof HTMLElement && item.offsetWidth > 0 ? item.getBoundingClientRect().width / item.offsetWidth : 1
    const apart = Math.max(own.left - valueEnd, valueStart - own.right) / scale
    return apart > Number.parseFloat(getComputedStyle(mark).fontSize) ? [{...at, apart: Math.round(apart)}] : []
  })
}
