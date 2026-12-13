// Dashed edges drawn over another stroke along the same outline, which shows in their gaps (probe call `dashUnderlays`).
import {dashCrossfadeSlack, outlineCoincidence, outlineSamples, outlineShare, strokeShownAlpha} from '../constants.js'
import type {DashUnderlay} from '../types.js'
import {dotted, longestDash, strokeScale, transformScale} from './dashes.js'
import {colorAlpha, describe, effectiveOpacity, px, visible, type OpacityCache} from './paint.js'

/** An SVG shape's stroke as it is painted: its outline on the page, its width there, and how opaque it is drawn. */
interface PaintedStroke {
  element: SVGGeometryElement
  box: DOMRect
  /** Its width on the page, in CSS px. */
  width: number
  /** Its opacity, its ancestors' and its `stroke-opacity`, multiplied: how strongly it is drawn, before its color's own alpha. */
  opacity: number
  /** Its dash pattern and offset, as computed. */
  pattern: string
  /** Its longest dash, in CSS px, 0 when it is solid. */
  dash: number
  /** Points along its outline on the page, evenly spaced by length from its start, read when first needed. */
  points?: DOMPoint[]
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
    strokes.push({
      element,
      box: element.getBoundingClientRect(),
      width: width * transformScale(element, style),
      opacity,
      pattern: `${style.strokeDasharray} ${style.strokeDashoffset}`,
      dash: longestDash(style.strokeDasharray, element) * strokeScale(element, style),
    })
  }
  return strokes
}

/** Points along a stroke's outline on the page, from its start to its end (a closed shape's end is its start). */
function outline(stroke: PaintedStroke): DOMPoint[] {
  if (stroke.points) return stroke.points
  const {element} = stroke
  const matrix = element.getScreenCTM()
  const total = element.getTotalLength()
  stroke.points = Array.from({length: outlineSamples + 1}, (_, index) => {
    const point = element.getPointAtLength((total * index) / outlineSamples)
    return matrix ? point.matrixTransform(matrix) : point
  })
  return stroke.points
}

/** How far a point is from a polyline. */
function distanceTo(point: DOMPoint, line: readonly DOMPoint[]): number {
  let nearest = Number.POSITIVE_INFINITY
  line.forEach((to, index) => {
    const from = line[index - 1]
    if (!from) return
    const dx = to.x - from.x
    const dy = to.y - from.y
    const length = dx * dx + dy * dy
    const along = length ? Math.max(0, Math.min(1, ((point.x - from.x) * dx + (point.y - from.y) * dy) / length)) : 0
    nearest = Math.min(nearest, Math.hypot(point.x - from.x - along * dx, point.y - from.y - along * dy))
  })
  return nearest
}

/** Whether `under` runs along `dashed`: its boxes' sides within the two strokes' reach, then nearly all its outline too. */
function runsAlong(under: PaintedStroke, dashed: PaintedStroke): boolean {
  const reach = (under.width + dashed.width) / 2
  if (!(['left', 'top', 'right', 'bottom'] as const).every(side => Math.abs(under.box[side] - dashed.box[side]) < reach)) return false
  const line = outline(dashed)
  const near = outline(under).filter(point => distanceTo(point, line) <= reach).length
  return near >= outlineShare * (outlineSamples + 1)
}

/** Whether two strokes paint their dashes in the same places: one dash pattern, as long on the page, on one outline. */
function sameDashes(a: PaintedStroke, b: PaintedStroke): boolean {
  if (a.pattern !== b.pattern || Math.abs(a.dash - b.dash) > outlineCoincidence) return false
  const theirs = outline(b)
  return outline(a).every((point, index) => {
    const other = theirs[index]
    return !!other && Math.hypot(point.x - other.x, point.y - other.y) <= outlineCoincidence
  })
}

/** The item a shape is drawn for: the nearest entity or unit around it, so an edge is compared with its own item's strokes. */
const itemOf = (element: Element) => element.closest('[data-entity-id], [data-projections-unit], [data-projections-ring-item]')

/** The nearest element that holds both of two. */
function commonAncestor(a: Element, b: Element): Element | null {
  let ancestor: Element | null = a.parentElement
  while (ancestor && !ancestor.contains(b)) ancestor = ancestor.parentElement
  return ancestor
}

/**
 * Every dashed edge drawn over another stroke of its item (the nearest entity or unit around both) along the same
 * outline: an SVG shape whose dashes are longer than 2px, painted after a shape whose outline runs within the two
 * strokes' reach of its own, which shows between its dashes. Another item's edge beside it (a folder's ring round its
 * one file) is a neighbour, not an underlay. A
 * dashed edge's gaps show the surface it edges, so a card's plain border doesn't stay under its removed edge. A stroke
 * that fades out as the dashes fade in (the two drawn together no stronger than what holds them) is a crossfade, not an
 * underlay; one with the same dashes in the same places draws no gaps of its own.
 */
export function dashUnderlays(root: Element = document.body): DashUnderlay[] {
  const cache: OpacityCache = new Map()
  const strokes = paintedStrokes(root, cache)
  const found: DashUnderlay[] = []
  for (const dashed of strokes) {
    if (dashed.dash <= dotted) continue
    for (const under of strokes) {
      // Painted first: it comes before the dashed shape in the document.
      if (under === dashed || !(under.element.compareDocumentPosition(dashed.element) & Node.DOCUMENT_POSITION_FOLLOWING)) continue
      if (itemOf(under.element) !== itemOf(dashed.element)) continue
      if (!runsAlong(under, dashed) || sameDashes(under, dashed)) continue
      const holder = commonAncestor(dashed.element, under.element)
      const around = holder ? effectiveOpacity(holder, cache) : 1
      if (dashed.opacity + under.opacity <= around * (1 + dashCrossfadeSlack)) continue
      found.push({element: describe(dashed.element), under: describe(under.element)})
    }
  }
  return found
}
