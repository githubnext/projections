// The kit's `ValueList` separators alone on a line (part of the probe call `textBreaks`).
import type {WordBreak} from '../types.js'
import {describe, visible} from './paint.js'

/**
 * The kit's `ValueList` separators drawn on a line of their own, below the last line of the value before them, whatever
 * that value ends in (`fn(args)|,`, `References| ·`).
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
    if (own.top <= before.top + before.height / 2) return []
    const text = shown.map(node => node.data).join('')
    return [{element: describe(item), text: `${text.trimEnd().slice(-12)}|${mark.textContent}`}]
  })
}
