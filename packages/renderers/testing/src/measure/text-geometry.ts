// The geometry text is measured in: its edges, ink, scale and the boxes that clip it.
import {px} from './paint.js'
import {roughPxQuoteScale} from '../constants.js'

/**
 * How far past an edge text may reach before it counts, in CSS px: a pixel, for layout's rounding and for capitals'
 * ink, which the canvas measures a fraction of a pixel taller than the `cap` a trimmed box ends at.
 */
export const textTolerance = 1

export interface Edges {
  top: number
  bottom: number
  left: number
  right: number
}

/** How far glyphs reach above and below their baseline, unscaled. */
export interface Ink {
  ascent: number
  descent: number
}

/** A text node to measure: its words' line fragments as drawn, its font's baseline and ink, and its drawn scale. */
export interface Measured {
  node: Text
  text: string
  fragments: DOMRect[]
  /** The baseline's depth under a fragment's top, unscaled. */
  baseline: number
  /** Its font, for the canvas, and the ink of all its glyphs: an upper bound on any line's. */
  font: string
  ink: Ink
  scale: number
  /** The box holding its lines: the nearest ancestor that isn't inline. */
  block: HTMLElement
}

/** How much an element is drawn scaled from its layout: its drawn height over its laid-out height, 1 when it has none. */
export function drawnScale(element: HTMLElement): number {
  return element.offsetHeight > 0 ? element.getBoundingClientRect().height / element.offsetHeight : 1
}

/** An element's padding box as drawn, where its overflow clips (`overflow: clip` past its `overflow-clip-margin`). */
export function paddingBox(element: HTMLElement, style: CSSStyleDeclaration): Edges {
  const box = element.getBoundingClientRect()
  const scale = drawnScale(element)
  // A clip margin lets a box that clips (`overflow: clip`) draw past its edge, on each axis it clips.
  const margin = px(/[\d.]+px/u.exec(style.getPropertyValue('overflow-clip-margin'))?.[0] ?? '0') * scale
  const [across, down] = [style.overflowX === 'clip' ? margin : 0, style.overflowY === 'clip' ? margin : 0]
  return {
    top: box.top + px(style.borderTopWidth) * scale - down,
    bottom: box.bottom - px(style.borderBottomWidth) * scale + down,
    left: box.left + px(style.borderLeftWidth) * scale - across,
    right: box.right - px(style.borderRightWidth) * scale + across,
  }
}

export const rounded = (value: number) => Math.round(value * roughPxQuoteScale) / roughPxQuoteScale
