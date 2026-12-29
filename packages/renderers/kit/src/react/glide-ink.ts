// Where the blocks of a page draw their marks (text and pictures), for the page glide's covers (glide-covers.ts): a block
// covers only what it draws, not the whole of its box.
import type {GlideBox} from '../scope-glide.js'
import {glideElementLimit} from '../constants/glide-blocks.js'
import {glideUnclippedReachPx} from '../constants/glide-cover.js'

/** A box spanning both of two boxes (either may be absent). */
function span(a: GlideBox | undefined, b: GlideBox | undefined): GlideBox | undefined {
  if (!a || !b) return a ?? b
  const [left, top] = [Math.min(a.x, b.x), Math.min(a.y, b.y)]
  const [right, bottom] = [Math.max(a.x + a.width, b.x + b.width), Math.max(a.y + a.height, b.y + b.height)]
  return {x: left, y: top, width: right - left, height: bottom - top}
}

/**
 * Whether `element`, drawn with `style`, draws nothing anyone sees: hidden, or clipped to a pixel as text only assistive
 * technology reads is (an `sr-only` note), whose lines still lay out at full size.
 */
function unseen(element: Element, style: CSSStyleDeclaration): boolean {
  if (style.visibility === 'hidden' || style.display === 'none') return true
  const {width, height} = element.getBoundingClientRect()
  return (width <= 1 || height <= 1) && (style.overflowX !== 'visible' || style.clipPath !== 'none')
}

/** The part of `box` inside `bounds`; undefined when none is. */
function inside(box: GlideBox | undefined, bounds: GlideBox): GlideBox | undefined {
  if (!box) return undefined
  const [left, top] = [Math.max(box.x, bounds.x), Math.max(box.y, bounds.y)]
  const [right, bottom] = [Math.min(box.x + box.width, bounds.x + bounds.width), Math.min(box.y + box.height, bounds.y + bounds.height)]
  if (right <= left || bottom <= top) return undefined
  return {x: left, y: top, width: right - left, height: bottom - top}
}

/**
 * `drawn`, what `element` (drawn with `style`) holds draws, as far as it shows it: inside its box along each axis it
 * clips what overflows on, and as drawn along one it lets overflow (a label clipped across whose glyphs reach above).
 */
function clipped(drawn: GlideBox | undefined, element: Element, style: CSSStyleDeclaration): GlideBox | undefined {
  const [across, down] = [style.overflowX !== 'visible', style.overflowY !== 'visible']
  if (!drawn || (!across && !down)) return drawn
  const own = boxOf(element)
  if (!own) return undefined
  const bounds = {
    x: across ? own.x : drawn.x,
    y: down ? own.y : drawn.y,
    width: across ? own.width : drawn.width,
    height: down ? own.height : drawn.height,
  }
  return inside(drawn, bounds)
}

/** `element`'s box on screen; undefined when it has no area. */
function boxOf(element: Element): GlideBox | undefined {
  const {x, y, width, height} = element.getBoundingClientRect()
  return width && height ? {x, y, width, height} : undefined
}

/** Elements drawn whole as marks of their own, whose box is what they draw. */
const pictures = new Set(['svg', 'img', 'canvas', 'video'])

/** Where the blocks of a page draw their marks: each one's box around them all (`ink`), or in parts (`parts`). */
export interface InkReader {
  ink: (element: Element) => GlideBox | undefined
  parts: (element: Element) => GlideBox[]
}

/**
 * Where each element draws its marks on screen as the change starts: the box around its text and pictures, and those
 * of what it holds that moves with it (not `apart`, which goes its own way and covers for itself), each measured once,
 * as far as an element that clips what overflows it lets them show, leaving out what is drawn only late (`late`);
 * undefined for one that draws none. Or in parts: the box around its own text, and each such element's it holds, as
 * a row's name, value and status are, rather than one box spanning the gaps between them. A block covers only what it
 * draws: its box may reach where it draws nothing (a column the new view draws wider, the padding around a row's
 * text). It looks at no more than `glideElementLimit` elements, as the glide's measure does: past that, an element
 * covers its whole box.
 */
export function inkBoxes(late: (element: Element) => boolean, apart: (element: Element) => boolean = () => false): InkReader {
  const known = new Map<Element, GlideBox | undefined>()
  let looked = 0
  /** The box around the text `element` holds itself, and each of the elements it holds that moves with it. */
  const pieces = (element: Element): (GlideBox | undefined)[] => {
    const range = element.ownerDocument.createRange()
    let text: GlideBox | undefined
    const held: (GlideBox | undefined)[] = []
    for (const node of element.childNodes) {
      if (looked >= glideElementLimit) return [boxOf(element)]
      if (node instanceof Element && !apart(node)) held.push(ink(node))
      if (node.nodeType !== Node.TEXT_NODE || !node.textContent?.trim()) continue
      range.selectNodeContents(node)
      for (const {x, y, width, height} of range.getClientRects()) if (width && height) text = span(text, {x, y, width, height})
    }
    return [text, ...held]
  }
  /** `element`'s marks in parts, each as far as it shows them; undefined for one drawn late or unseen. */
  const measured = (element: Element): (GlideBox | undefined)[] | undefined => {
    if (late(element)) return undefined
    if (looked >= glideElementLimit) return [boxOf(element)]
    looked += 1
    const style = getComputedStyle(element)
    if (unseen(element, style)) return undefined
    if (pictures.has(element.localName)) return [boxOf(element)]
    return pieces(element).map(piece => clipped(piece, element, style))
  }
  const split = new Map<Element, GlideBox[]>()
  function ink(element: Element): GlideBox | undefined {
    if (known.has(element)) return known.get(element)
    const drawn = (measured(element) ?? []).filter(piece => piece !== undefined)
    split.set(element, drawn)
    const whole = drawn.reduce<GlideBox | undefined>((all, piece) => span(all, piece), undefined)
    known.set(element, whole)
    return whole
  }
  return {
    ink,
    parts(element) {
      ink(element)
      return split.get(element) ?? []
    },
  }
}

/** As far as a mark can show where nothing clips it: all the page, and further. */
const unclipped: GlideBox = {
  x: -glideUnclippedReachPx,
  y: -glideUnclippedReachPx,
  width: 2 * glideUnclippedReachPx,
  height: 2 * glideUnclippedReachPx,
}

/** The box an element clips what it holds to, on each axis it clips: undefined for one that clips nothing. */
function clipOfOwn(element: Element): GlideBox | undefined {
  const style = getComputedStyle(element)
  const [across, down] = [style.overflowX !== 'visible', style.overflowY !== 'visible']
  if ((!across && !down) || style.display === 'contents') return undefined
  const own = boxOf(element)
  if (!own) return {x: 0, y: 0, width: 0, height: 0}
  return {
    x: across ? own.x : unclipped.x,
    y: down ? own.y : unclipped.y,
    width: across ? own.width : unclipped.width,
    height: down ? own.height : unclipped.height,
  }
}

/**
 * Where on screen whatever an element holds can show, through each element around it that clips what overflows it, on
 * each axis it clips, as far out as they move with it (`moves`, false for the first that doesn't: a scroller a row
 * slides through, whose clip stays where it is while the row moves). Past that, nothing is taken as clipped, so what
 * covers is never less than what shows.
 */
export function clipBounds(moves: (element: Element) => boolean): (element: Element | null) => GlideBox {
  const own = new Map<Element, GlideBox | undefined>()
  const clipOf = (element: Element) => {
    if (!own.has(element)) own.set(element, clipOfOwn(element))
    return own.get(element)
  }
  return element => {
    let shown = unclipped
    for (let at = element; at && moves(at); at = at.parentElement) {
      const limit = clipOf(at)
      if (limit) shown = inside(shown, limit) ?? {...limit, width: 0, height: 0}
    }
    return shown
  }
}

/** The part of `box` inside `bounds`: undefined when none is. */
export const within = (box: GlideBox, bounds: GlideBox) => inside(box, bounds)
