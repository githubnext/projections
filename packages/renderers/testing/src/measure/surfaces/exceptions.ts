// A renderer's reviewed exceptions to the `unchecked-surfaces` check (probe call `surfaces`): CSS selectors, each with
// the reason what it matches is drawn outside the kit's marked primitives.
import {describe} from '../paint.js'

/** The element a renderer declares its reviewed exceptions on, as JSON from CSS selectors to reasons. */
const declared = '[data-projections-unchecked-surfaces]'

interface Exception {
  selector: string
  reason: string
}

/** The renderer's declared exceptions, and the declarations that aren't a map of valid selectors to reasons. */
export function exceptions(root: Element): {list: Exception[]; invalid: string[]} {
  const list: Exception[] = []
  const invalid: string[] = []
  for (const element of [root, ...root.querySelectorAll(declared)]) {
    const text = element.getAttribute('data-projections-unchecked-surfaces')
    if (text === null) continue
    let parsed: unknown
    try {
      parsed = JSON.parse(text)
    } catch {
      invalid.push(`${describe(element)}'s data-projections-unchecked-surfaces isn't JSON`)
      continue
    }
    if (typeof parsed !== 'object' || parsed === null || Array.isArray(parsed)) {
      invalid.push(`${describe(element)}'s data-projections-unchecked-surfaces isn't a map of selectors to reasons`)
      continue
    }
    for (const [selector, reason] of Object.entries(parsed)) {
      if (typeof reason !== 'string' || !reason.trim()) {
        invalid.push(`The exception ${selector} gives no reason`)
        continue
      }
      try {
        document.createDocumentFragment().querySelector(selector)
      } catch {
        invalid.push(`The exception ${selector} isn't a CSS selector`)
        continue
      }
      list.push({selector, reason})
    }
  }
  return {list, invalid}
}
