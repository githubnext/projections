// Dashed edges drawn over another stroke along the same outline, which shows in their gaps (probe call `dashUnderlays`).
import {dashCrossfadeSlack, strokeShownAlpha} from '../constants.js'
import type {DashUnderlay} from '../types.js'
import {dotted, longestDash, strokeScale} from './dashes.js'
import {colorAlpha, describe, effectiveOpacity, px, visible, type OpacityCache} from './paint.js'

/** An SVG shape's stroke as it is painted: its outline on the page, its width there, and how opaque it is drawn. */
interface PaintedStroke {
  element: SVGGeometryElement
  box: DOMRect
  width: number
  /** Its opacity, its ancestors' and its `stroke-opacity`, multiplied: how strongly it is drawn, before its color's own alpha. */
  opacity: number
  /** Its dash pattern and offset, as computed: two shapes with the same draw their dashes and gaps in the same places. */
  pattern: string
  /** Its longest dash, in CSS px, 0 when it is solid. */
  dash: number
}

/** Every SVG shape in `root` that draws a stroke a reader sees. */
function paintedStrokes(root: Element, cache: OpacityCache): PaintedStroke[] {
  const strokes: PaintedStroke[] = []
  for (const element of root.querySelectorAll('*')) {
    if (!(element instanceof SVGGeometryElement) || !visible(element, cache)) continue
    const style = getComputedStyle(element)
    const width = px(style.strokeWidth)
    const opacity = effectiveOpacity(element, cache) * Number(style.strokeOpacity)
    if (style.stroke === 'none' || width <= 0 || opacity * colorAlpha(style.stroke) <= strokeShownAlpha) continue
    const scale = strokeScale(element, style)
    strokes.push({
      element,
      box: element.getBoundingClientRect(),
      width: width * scale,
      opacity,
      pattern: `${style.strokeDasharray} ${style.strokeDashoffset}`,
      dash: longestDash(style.strokeDasharray, element) * scale,
    })
  }
  return strokes
}

/** Whether two strokes run along the same outline: on every side of their boxes, their bands overlap. */
function sameOutline(a: PaintedStroke, b: PaintedStroke): boolean {
  const reach = (a.width + b.width) / 2
  return (['left', 'top', 'right', 'bottom'] as const).every(side => Math.abs(a.box[side] - b.box[side]) < reach)
}

/** The nearest element that holds both of two. */
function commonAncestor(a: Element, b: Element): Element | null {
  let ancestor: Element | null = a.parentElement
  while (ancestor && !ancestor.contains(b)) ancestor = ancestor.parentElement
  return ancestor
}

/**
 * Every dashed edge drawn over another stroke along the same outline: an SVG shape whose dashes are longer than 2px,
 * painted after a shape whose stroke runs on every side within the two strokes' widths of its own, which shows between
 * its dashes. A dashed edge's gaps show the surface it edges, so a card's plain border doesn't stay under its removed
 * edge. A stroke that fades out as the dashes fade in (the two drawn together no stronger than what holds them) is a
 * crossfade, not an underlay; one with the same dashes in the same places draws no gaps of its own.
 */
export function dashUnderlays(root: Element = document.body): DashUnderlay[] {
  const cache: OpacityCache = new Map()
  const strokes = paintedStrokes(root, cache)
  const found: DashUnderlay[] = []
  for (const dashed of strokes) {
    if (dashed.dash <= dotted) continue
    for (const under of strokes) {
      if (under === dashed || under.pattern === dashed.pattern || !sameOutline(dashed, under)) continue
      // Painted first: it comes before the dashed shape in the document and doesn't hold it.
      if (!(under.element.compareDocumentPosition(dashed.element) & Node.DOCUMENT_POSITION_FOLLOWING)) continue
      const holder = commonAncestor(dashed.element, under.element)
      const around = holder ? effectiveOpacity(holder, cache) : 1
      if (dashed.opacity + under.opacity <= around * (1 + dashCrossfadeSlack)) continue
      found.push({element: describe(dashed.element), under: describe(under.element)})
    }
  }
  return found
}
