// Where the blocks of a page draw their marks (text and pictures), for the page glide's covers (glide-covers.ts): a block
// covers only what it draws, not the whole of its box.
import type {GlideBox} from '../scope-glide.js'

/** A box spanning both of two boxes (either may be absent). */
function span(a: GlideBox | undefined, b: GlideBox | undefined): GlideBox | undefined {
  if (!a || !b) return a ?? b
  const [left, top] = [Math.min(a.x, b.x), Math.min(a.y, b.y)]
  const [right, bottom] = [Math.max(a.x + a.width, b.x + b.width), Math.max(a.y + a.height, b.y + b.height)]
  return {x: left, y: top, width: right - left, height: bottom - top}
}

/**
 * Whether `element` draws nothing anyone sees: hidden, or clipped to a pixel as text only assistive technology reads is
 * (an `sr-only` note), whose lines still lay out at full size.
 */
function unseen(element: Element): boolean {
  const style = getComputedStyle(element)
  if (style.visibility === 'hidden' || style.display === 'none') return true
  const {width, height} = element.getBoundingClientRect()
  return (width <= 1 || height <= 1) && (style.overflowX !== 'visible' || style.clipPath !== 'none')
}

/** Elements drawn whole as marks of their own, whose box is what they draw. */
const pictures = new Set(['svg', 'img', 'canvas', 'video'])

/**
 * Where each element draws its marks on screen as the change starts: the box around its text and pictures, and those
 * of what it holds, each measured once, leaving out what is drawn only late (`late`); undefined for one that draws none. A block covers only what it draws: its box may reach where
 * it draws nothing (a column the new view draws wider, the padding around a row's text).
 */
export function inkBoxes(late: (element: Element) => boolean): (element: Element) => GlideBox | undefined {
  const known = new Map<Element, GlideBox | undefined>()
  const ink = (element: Element): GlideBox | undefined => {
    if (known.has(element)) return known.get(element)
    let drawn: GlideBox | undefined
    if (late(element) || unseen(element)) drawn = undefined
    else if (pictures.has(element.localName)) {
      const {x, y, width, height} = element.getBoundingClientRect()
      drawn = width && height ? {x, y, width, height} : undefined
    } else {
      const range = element.ownerDocument.createRange()
      for (const node of element.childNodes) {
        if (node instanceof Element) drawn = span(drawn, ink(node))
        if (node.nodeType !== Node.TEXT_NODE || !node.textContent?.trim()) continue
        range.selectNodeContents(node)
        for (const {x, y, width, height} of range.getClientRects()) if (width && height) drawn = span(drawn, {x, y, width, height})
      }
    }
    known.set(element, drawn)
    return drawn
  }
  return ink
}
