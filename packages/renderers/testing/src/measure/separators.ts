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
    // A value cut short (an ellipsis) ends where the box that cuts it does: its hidden characters have no place.
    let valueEnd = before.right
    for (let box = last.parentElement; box && box !== item; box = box.parentElement) {
      if (getComputedStyle(box).overflowX !== 'visible' && box.scrollWidth > box.clientWidth + overflowSlack) {
        valueEnd = box.getBoundingClientRect().right
        break
      }
    }
    const apart = own.left - valueEnd
    return apart > Number.parseFloat(getComputedStyle(mark).fontSize) ? [{...at, apart: Math.round(apart)}] : []
  })
}
