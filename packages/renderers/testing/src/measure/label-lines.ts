// Labels out of line with their value's first line (probe call `labelLines`).
import type {LabelLine} from '../types.js'
import {describe, effectiveOpacity, visible} from './paint.js'
import {textNodes} from './text-breaks.js'
import {listedFindings, paintedAlpha, quotedWords} from '../constants.js'

/** An element's text that shows: neither visually hidden nor hidden by its visibility or opacity (a chip's reserve). */
const shownNodes = (element: Element) =>
  textNodes(element).filter(node => {
    const parent = node.parentElement
    return parent !== null && getComputedStyle(parent).visibility === 'visible' && effectiveOpacity(parent) > paintedAlpha
  })

/** The box of the first character an element draws, or undefined when it draws none. */
function firstGlyph(element: Element, range: Range): DOMRect | undefined {
  for (const node of shownNodes(element)) {
    for (let offset = node.data.search(/\S/u); offset >= 0 && offset < node.data.length; offset++) {
      if (/\s/u.test(node.data.charAt(offset))) continue
      range.setStart(node, offset)
      range.setEnd(node, offset + 1)
      const box = range.getBoundingClientRect()
      if (box.width || box.height) return box
    }
  }
  return undefined
}

/** The text an element shows, as one line, at most 40 characters. */
const shown = (element: Element) =>
  shownNodes(element)
    .map(node => node.data)
    .join('')
    .replaceAll(/\s+/gu, ' ')
    .trim()
    .slice(0, quotedWords)

/**
 * Each name of a description list (`dt`, as the kit's `Field` and `Fact` draw theirs) drawn beside its value (the `dd`
 * after it) whose first line isn't on the value's first line: a value that wraps lines its name up with where it
 * starts, else its earlier lines read as the row before's. Compared by the middle of their first characters, within
 * half the smaller one's height. A value drawn under its name (no room beside it) is passed by. At most 20.
 */
export function labelLines(root: Element = document.body): LabelLine[] {
  const found: LabelLine[] = []
  const range = document.createRange()
  for (const name of root.querySelectorAll('dt')) {
    const value = name.nextElementSibling
    if (!(value instanceof HTMLElement) || value.tagName !== 'DD' || name.closest('svg') || !visible(name) || !visible(value)) continue
    const label = firstGlyph(name, range)
    const start = firstGlyph(value, range)
    // Beside it: the value starts past the name's whole box, not under it (a stacked list's indented `dd`).
    if (!label || !start || start.left < name.getBoundingClientRect().right) continue
    const offset = start.top + start.height / 2 - (label.top + label.height / 2)
    if (Math.abs(offset) <= Math.min(label.height, start.height) / 2) continue
    found.push({
      element: describe(name.closest('[data-entity-id]') ?? name),
      label: shown(name),
      value: shown(value),
      offset: Math.round(offset * 2) / 2,
    })
    if (found.length >= listedFindings) break
  }
  return found
}
