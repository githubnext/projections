// Dashed edges drawn over another stroke along the same outline, which shows in their gaps (probe call `dashUnderlays`).
import {dashCrossfadeSlack, opaqueFillAlpha, outlineCoincidence, outlineSamples, outlineShare, strokeShownAlpha} from '../constants.js'
import type {DashUnderlay} from '../types.js'
import {paintedDashes, sameCycle, type PaintedDashes} from './dash-pattern.js'
import {dotted, focusRings, longestDash, strokeScale, transformScale} from './dashes.js'
import {colorAlpha, describe, effectiveOpacity, px, visible, type OpacityCache} from './paint.js'
import {offSystem} from './off-system.js'

/** An SVG shape's stroke as it is painted: its outline on the page, its width there, and how opaque it is drawn. */
interface PaintedStroke {
  element: SVGGeometryElement
  box: DOMRect
  /** Its width on the page, in CSS px. */
  width: number
  /** How far its caps reach past each dash's end, in CSS px: half its width, or none for butt caps. */
  capReach: number
  /** Its opacity, its ancestors' and its `stroke-opacity`, multiplied: how strongly it is drawn, before its color's own alpha. */
  opacity: number
  /** Where it paints its dashes; undefined when it is solid. */
  dashes: PaintedDashes | undefined
  /** Its longest dash, in CSS px, 0 when it is solid. */
  dash: number
  /** Its fill hides what it is painted over. */
  opaqueFill: boolean
  /** Points along its outline on the page, evenly spaced by length from its start, read when first needed. */
  points?: DOMPoint[]
}

/** Every SVG shape in `root` that draws a stroke a reader sees, focus rings and subtrees off the design system aside. */
function paintedStrokes(root: Element, cache: OpacityCache): PaintedStroke[] {
  const strokes: PaintedStroke[] = []
  const focusRing = focusRings(root)
  const exempt = offSystem(root)
  for (const element of root.querySelectorAll('*')) {
    if (!(element instanceof SVGGeometryElement) || exempt(element) || focusRing(element) || !visible(element, cache)) continue
    const style = getComputedStyle(element)
    const width = px(style.strokeWidth) * transformScale(element, style)
    const opacity = effectiveOpacity(element, cache) * Number(style.strokeOpacity)
    if (style.stroke === 'none' || width <= 0 || opacity * colorAlpha(style.stroke) <= strokeShownAlpha) continue
    const scale = strokeScale(element, style)
    const fill = style.fill === 'none' ? 0 : colorAlpha(style.fill) * Number(style.fillOpacity) * Number(style.opacity)
    strokes.push({
      element,
      box: element.getBoundingClientRect(),
      width,
      capReach: style.strokeLinecap === 'butt' ? 0 : width / 2,
      opacity,
      dashes: paintedDashes(element, style, scale),
      dash: longestDash(style.strokeDasharray, element) * scale,
      opaqueFill: fill >= opaqueFillAlpha,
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

/** Whether a point on the page lies in a shape's fill. */
function inFill(element: SVGGeometryElement, point: DOMPoint): boolean {
  const matrix = element.getScreenCTM()
  return element.isPointInFill(matrix ? point.matrixTransform(matrix.inverse()) : point)
}

/**
 * Whether `under` shows along `dashed`: their boxes overlap within the two strokes' reach, and nearly all of `under`'s
 * outline runs within that reach of `dashed`'s, not hidden by `dashed`'s opaque fill (its stroke wholly inside it).
 */
function showsAlong(under: PaintedStroke, dashed: PaintedStroke): boolean {
  const reach = (under.width + dashed.width) / 2
  const {box: a} = under
  const {box: b} = dashed
  if (a.left > b.right + reach || b.left > a.right + reach || a.top > b.bottom + reach || b.top > a.bottom + reach) return false
  const line = outline(dashed)
  const shown = outline(under).filter(point => {
    const distance = distanceTo(point, line)
    if (distance > reach) return false
    return !(dashed.opaqueFill && distance >= under.width / 2 && inFill(dashed.element, point))
  })
  return shown.length >= outlineShare * (outlineSamples + 1)
}

/**
 * Whether `under` paints its dashes only where `dashed` paints its own: one outline, the same dashes at the same phase,
 * and caps that reach no further into the gaps.
 */
function sameDashes(under: PaintedStroke, dashed: PaintedStroke): boolean {
  if (!under.dashes || !dashed.dashes || !sameCycle(under.dashes, dashed.dashes)) return false
  if (under.capReach > dashed.capReach + outlineCoincidence) return false
  const theirs = outline(dashed)
  return outline(under).every((point, index) => {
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

/** Whether `under` is painted before `dashed`, in the same item. */
const paintedUnder = (under: PaintedStroke, dashed: PaintedStroke) =>
  under !== dashed &&
  !!(under.element.compareDocumentPosition(dashed.element) & Node.DOCUMENT_POSITION_FOLLOWING) &&
  itemOf(under.element) === itemOf(dashed.element)

/**
 * Every dashed edge drawn over another stroke of its item (the nearest entity or unit around both) along the same
 * outline: an SVG shape whose dashes are longer than 2px, painted after a shape whose outline runs within the two
 * strokes' reach of its own, which shows between its dashes. Another item's edge beside it (a folder's ring round its
 * one file) is a neighbour, not an underlay, and focus rings are exempt. A dashed edge's gaps show the surface it edges,
 * so a card's plain border doesn't stay under its removed edge. A stroke that fades out as the dashes fade in (the two
 * drawn together no stronger than what holds them) is a crossfade, not an underlay; one whose dashes fall where the
 * edge's do draws no gaps of its own; and one the edge's opaque fill covers doesn't show.
 */
export function dashUnderlays(root: Element = document.body): DashUnderlay[] {
  const cache: OpacityCache = new Map()
  const strokes = paintedStrokes(root, cache)
  const found: DashUnderlay[] = []
  for (const dashed of strokes) {
    if (dashed.dash <= dotted) continue
    for (const under of strokes) {
      if (!paintedUnder(under, dashed) || !showsAlong(under, dashed) || sameDashes(under, dashed)) continue
      const holder = commonAncestor(dashed.element, under.element)
      const around = holder ? effectiveOpacity(holder, cache) : 1
      if (dashed.opacity + under.opacity <= around * (1 + dashCrossfadeSlack)) continue
      found.push({element: describe(dashed.element), under: describe(under.element)})
    }
  }
  return found
}
