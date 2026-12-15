// What the craft probes share: what counts as shown, and the marks drawn to stand out.
import {effectiveOpacity, visuallyHidden} from '../paint.js'
import {paintedAlpha} from '../../constants.js'

/** A change mark: drawn to stand out, so never counted as a box a reader must look past. */
export const changeMark = '[data-change], [data-chip-change], [data-change-hue], .pk-value-change'

/** Whether an element is painted: it has a box, isn't hidden or transparent, and neither it nor an ancestor is `sr-only`. */
export function shown(element: Element): boolean {
  const box = element.getBoundingClientRect()
  if (box.width <= 0 || box.height <= 0) return false
  const style = getComputedStyle(element)
  if (style.visibility === 'hidden' || effectiveOpacity(element) <= paintedAlpha) return false
  for (let node: Element | null = element; node; node = node.parentElement) {
    if (visuallyHidden(node, node === element ? style : getComputedStyle(node))) return false
  }
  return true
}

/** The box a text node's line runs in: its nearest ancestor (within `root`) that isn't inline. */
function containerOf(node: Node, root: Element): Element {
  for (let element = node.parentElement; element && element !== root; element = element.parentElement) {
    const {display} = getComputedStyle(element)
    if (display !== 'inline' && display !== 'contents') return element
  }
  return root
}

/**
 * The text an element shows: not what only assistive technology hears (`sr-only`), nor a `title`. Text split by inline
 * markup stays joined as painted (`Transparent<strong>Compiler</strong>`); separate boxes (blocks, cells, chips) are
 * separate words.
 */
export function textOf(element: Element): string {
  let text = ''
  let last: Element | undefined
  const walker = document.createTreeWalker(element, NodeFilter.SHOW_TEXT)
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    const parent = node.parentElement
    if (!parent || !shown(parent)) continue
    const container = containerOf(node, element)
    text += `${last !== undefined && container !== last ? ' ' : ''}${node.textContent ?? ''}`
    last = container
  }
  return text.replaceAll(/\s+/gu, ' ').trim()
}
