// Which spacing the spacing check holds to the scale: text has no hard edge.
//
// Whole pixels and the space scale keep hard edges (borders, fills, shadows, icons and images) crisp and aligned: a
// fraction of a pixel between two of them blurs or misaligns one. Text has no such edge (its glyphs' shapes and side
// bearings, not a box, are where it starts), so spacing with text on one side may be any length, `em` included: between
// an icon and its words, between words, or around text in a box that paints nothing. An empty box that paints nothing
// isn't text, and a label trimmed to its capitals keeps its inset held, as that sizes the pill or band around it.
import {colorAlpha, px} from '../paint.js'
import {hardEdgeAlpha, hardEdgedItems} from '../../constants.js'

const sides = ['top', 'right', 'bottom', 'left'] as const

/** Elements that draw a box of content whatever they're styled with: graphics, embedded documents and form fields. */
const graphics = 'svg, img, canvas, video, iframe, object, embed, input, select, textarea'

/** Out-of-flow positions: such an element isn't a flex or grid item, and no gap sits beside it. */
const outOfFlow = new Set(['absolute', 'fixed'])

/** Whether an element draws a hard edge of its own: it's a graphic, or it paints a fill, a background image, a border or a shadow. */
function drawsEdge(element: Element, style: CSSStyleDeclaration): boolean {
  if (element.matches(graphics)) return true
  if (colorAlpha(style.backgroundColor) >= hardEdgeAlpha || style.backgroundImage !== 'none' || style.boxShadow !== 'none') return true
  return sides.some(
    side =>
      !['none', 'hidden'].includes(style.getPropertyValue(`border-${side}-style`)) &&
      px(style.getPropertyValue(`border-${side}-width`)) > 0 &&
      colorAlpha(style.getPropertyValue(`border-${side}-color`)) >= hardEdgeAlpha,
  )
}

/** Which elements draw a hard edge, themselves or anything in them, remembered for one measurement's walk. */
export class HardEdges {
  private readonly known = new Map<Element, boolean>()
  private readonly texts = new Map<Element, boolean>()

  /** Whether it, or anything in it, draws a hard edge. */
  within(element: Element): boolean {
    const known = this.known.get(element)
    if (known !== undefined) return known
    const style = getComputedStyle(element)
    const hard =
      style.display !== 'none' &&
      ((style.visibility !== 'hidden' && drawsEdge(element, style)) || [...element.children].some(child => this.within(child)))
    this.known.set(element, hard)
    return hard
  }

  /** Whether it shows text: a text node with more than white space, in it or anything in it shown. */
  private holdsText(element: Element): boolean {
    const known = this.texts.get(element)
    if (known !== undefined) return known
    const text =
      getComputedStyle(element).display !== 'none' &&
      [...element.childNodes].some(node =>
        node instanceof Element ? this.holdsText(node) : node.nodeType === Node.TEXT_NODE && (node.textContent ?? '').trim() !== '',
      )
    this.texts.set(element, text)
    return text
  }

  /**
   * Whether all its spacing sits beside text: it holds text and no hard edge. An empty element that paints nothing
   * isn't text: its spacing may sit between two hard edges, and is held to the scale.
   */
  besideText(element: Element): boolean {
    return !this.within(element) && this.holdsText(element)
  }

  /**
   * Whether a flex or grid container's gaps may fall between two hard edges: at least two of its items (its in-flow
   * children, through `display: contents`) draw them. Otherwise every gap has text, or nothing, on one side: an icon
   * beside its words, words beside words, a lone icon.
   */
  gapsBetween(container: Element): boolean {
    let hard = 0
    const count = (parent: Element) => {
      for (const child of parent.children) {
        const style = getComputedStyle(child)
        if (style.display === 'contents') count(child)
        else if (style.display !== 'none' && !outOfFlow.has(style.position) && this.within(child)) hard += 1
      }
    }
    count(container)
    return hard >= hardEdgedItems
  }
}
