// What the craft probes share: what counts as shown, and the marks drawn to stand out.
import {effectiveOpacity, visuallyHidden} from '../paint.js'

/** A change mark: drawn to stand out, so never counted as a box a reader must look past. */
export const changeMark = '[data-change], [data-change-hue], .pk-value-change'

/** Whether an element is painted: it has a box, isn't hidden or transparent, and neither it nor an ancestor is `sr-only`. */
export function shown(element: Element): boolean {
  const box = element.getBoundingClientRect()
  if (box.width <= 0 || box.height <= 0) return false
  const style = getComputedStyle(element)
  if (style.visibility === 'hidden' || effectiveOpacity(element) <= 0.01) return false
  for (let node: Element | null = element; node; node = node.parentElement) {
    if (visuallyHidden(node, node === element ? style : getComputedStyle(node))) return false
  }
  return true
}

/** The text an element shows: not what only assistive technology hears (`sr-only`), nor a `title`. */
export function textOf(element: Element): string {
  let text = ''
  const walker = document.createTreeWalker(element, NodeFilter.SHOW_TEXT)
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    const parent = node.parentElement
    if (parent && shown(parent)) text += ` ${node.textContent ?? ''}`
  }
  return text.replaceAll(/\s+/gu, ' ').trim()
}
