// The run of text a text node is set in: the inline content around it, between the boxes that set text apart.
import {colorAlpha} from './paint.js'
import {paintedAlpha} from '../constants.js'

/** Whether an element paints a box of its own (a badge, a pill, a tab): a fill, or a visible border. */
function paintsBox(style: CSSStyleDeclaration): boolean {
  if (colorAlpha(style.backgroundColor) > paintedAlpha || style.backgroundImage !== 'none') return true
  return (['top', 'right', 'bottom', 'left'] as const).some(
    side =>
      style.getPropertyValue(`border-${side}-style`) !== 'none' &&
      Number.parseFloat(style.getPropertyValue(`border-${side}-width`)) > 0 &&
      colorAlpha(style.getPropertyValue(`border-${side}-color`)) > paintedAlpha,
  )
}

/**
 * Whether an element sets the text in it apart from the text around it: a line break, a status mark
 * (`data-change-status`), a box that paints itself (a badge beside a sentence), or a block. An inline box that only
 * lays text out (`BreakableText`'s segment set whole, an inline flex box, and the items in it) flows with the text
 * around it.
 */
function separates(element: Element): boolean {
  if (element.localName === 'br' || element.hasAttribute('data-change-status')) return true
  const style = getComputedStyle(element)
  if (style.display === 'contents') return false
  if (paintsBox(style)) return true
  if (style.display.startsWith('inline')) return false
  // A flex or grid item is a block, but one in an atomic inline box that flows (a segment set whole) is laid out with
  // the text around it. A block in a plain inline box breaks its line.
  const parent = element.parentElement
  const atomic = parent ? ['inline-flex', 'inline-grid', 'inline-block'].includes(getComputedStyle(parent).display) : false
  return !(parent && atomic && !separates(parent))
}

/**
 * The text of the run a text node is set in, within `unit`: the text in document order around it, inside the nearest
 * element that sets text apart, up to the next element that does. A name set a word to a text node ("Send ", "Removed ",
 * "Email") is one run; a status word in a badge, after a line break or in a block of its own is a run of its own. In SVG,
 * the run is the text element.
 */
export function inlineRun(text: Node, unit: Element): string {
  // In SVG each text element is a line of its own, set where its coordinates put it.
  if (text.parentElement instanceof SVGElement) return text.parentElement.closest('text')?.textContent ?? text.textContent ?? ''
  let container = text.parentElement
  while (container && container !== unit && !separates(container)) container = container.parentElement
  const runs: string[] = ['']
  let at = -1
  const walker = document.createTreeWalker(container ?? unit, NodeFilter.SHOW_ELEMENT | NodeFilter.SHOW_TEXT)
  // Each element that sets text apart starts a run, and the text after it another: the walk ends a run on entering it
  // and on leaving it, which it finds as the next node outside it.
  const open: Element[] = []
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    while (open.length && !open.at(-1)?.contains(node)) {
      open.pop()
      runs.push('')
    }
    if (node instanceof Text) {
      if (node === text) at = runs.length - 1
      runs.push(`${runs.pop() ?? ''}${node.data}`)
    } else if (node instanceof Element && separates(node)) {
      runs.push('')
      open.push(node)
    }
  }
  return at < 0 ? (text.textContent ?? '') : (runs[at] ?? '')
}
