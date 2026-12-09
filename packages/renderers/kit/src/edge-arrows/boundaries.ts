// Boundaries round cards (a module's dotted outline, a region of a board) as routes see them: outlines to cross only
// to enter or leave, square to them and away from their corners, never to run along, and headings never to cross.
import {alongLimit, alongSlope, boundaryGutter, boundaryHeadingInset} from './constants.js'
import {arrowHeadReach} from '../arrowhead.js'
import type {ArrowBox, Point} from '../edge-arrows.js'

/**
 * A boundary round cards that routes respect (see `routeBoxEdge`'s `boundaries`): its outline's box, in drawing
 * units, and the box of its heading, the text it draws of its own, which no route crosses.
 */
export interface ArrowBoundary extends ArrowBox {
  /** Its heading's box, in the same units: no route crosses it. */
  heading?: ArrowBox | undefined
}

export {boundaryGutter}

/**
 * The padding a boundary keeps round its cards, on the sides routes enter by: room for an arrowhead, its straight
 * lead-in (`arrowHeadReach`) and `boundaryGutter` between the outline a route crosses and the head.
 */
export const boundaryPadding = Math.ceil(arrowHeadReach + boundaryGutter)

/** How near a corner of a boundary's outline no route crosses it: its rounded corner and a gutter. */
export const boundaryCornerClearance = 2 * boundaryGutter

/**
 * The boundary round `members` (see `ArrowBoundary`): `padding` (`boundaryPadding` by default) round their boxes,
 * and room above them for a heading `heading.height` tall, set in by `heading.inset` (`boundaryHeadingInset` by
 * default) from the boundary's left and top, `heading.width` wide, the outline wide enough to hold it; its box is the
 * heading's. Undefined for no members.
 */
export function boundaryAround(
  members: readonly ArrowBox[],
  {padding = boundaryPadding, heading}: {padding?: number; heading?: {width: number; height: number; inset?: number}} = {},
): ArrowBoundary | undefined {
  if (!members.length) return undefined
  const inset = heading?.inset ?? boundaryHeadingInset
  const above = heading ? Math.max(padding, inset + heading.height + boundaryGutter + padding) : padding
  const left = Math.min(...members.map(box => box.x)) - padding
  const top = Math.min(...members.map(box => box.y)) - above
  // Wide enough for the heading too, set in from both sides: the heading never sticks out of its outline.
  const right = Math.max(...members.map(box => box.x + box.width + padding), heading ? left + 2 * inset + heading.width : -Infinity)
  const bottom = Math.max(...members.map(box => box.y + box.height)) + padding
  return {
    x: left,
    y: top,
    width: right - left,
    height: bottom - top,
    ...(heading ? {heading: {x: left + inset, y: top + inset, width: heading.width, height: heading.height}} : {}),
  }
}

/** Whether a box holds a point, with `pad` round it (negative to shrink it). */
export const holds = (box: ArrowBox, point: Point, pad = 0): boolean =>
  point.x > box.x - pad && point.x < box.x + box.width + pad && point.y > box.y - pad && point.y < box.y + box.height + pad

/** The boundaries holding a box: those its middle is inside. */
export function holding(boundaries: readonly ArrowBoundary[], box: ArrowBox): Set<ArrowBoundary> {
  const middle = {x: box.x + box.width / 2, y: box.y + box.height / 2}
  return new Set(boundaries.filter(boundary => holds(boundary, middle)))
}

/** Whether a stretch from `a` to `b` runs along one of the boundary's sides, within `boundaryGutter` of it. */
function runsAlong(a: Point, b: Point, boundary: ArrowBox): boolean {
  const dx = b.x - a.x,
    dy = b.y - a.y,
    d = Math.hypot(dx, dy)
  if (d === 0) return false
  const {x, y, width, height} = boundary
  if (Math.abs(dy) / d < alongSlope && b.x > x && b.x < x + width) {
    if (Math.abs(b.y - y) < boundaryGutter || Math.abs(b.y - y - height) < boundaryGutter) return true
  }
  if (Math.abs(dx) / d < alongSlope && b.y > y && b.y < y + height) {
    if (Math.abs(b.x - x) < boundaryGutter || Math.abs(b.x - x - width) < boundaryGutter) return true
  }
  return false
}

/** Whether a point where a route crosses a boundary's outline is near one of its corners. */
function nearCorner(point: Point, boundary: ArrowBox): boolean {
  const xs = [boundary.x, boundary.x + boundary.width],
    ys = [boundary.y, boundary.y + boundary.height]
  return xs.some(x => ys.some(y => Math.hypot(point.x - x, point.y - y) < boundaryCornerClearance))
}

/**
 * Whether a route, sampled every few units along it (`samples`), keeps to the boundaries: it crosses no heading,
 * passes through no boundary but those holding its ends (`own`), crosses outlines away from their corners and never
 * runs along one.
 */
export function respectsBoundaries(
  samples: readonly Point[],
  boundaries: readonly ArrowBoundary[],
  own: ReadonlySet<ArrowBoundary>,
): boolean {
  if (!boundaries.length || samples.length < 2) return true
  let left = Infinity,
    right = -Infinity,
    top = Infinity,
    bottom = -Infinity
  for (const {x, y} of samples) {
    left = Math.min(left, x)
    right = Math.max(right, x)
    top = Math.min(top, y)
    bottom = Math.max(bottom, y)
  }
  const pad = boundaryGutter + 1
  const apart = (box: ArrowBox) =>
    box.x - pad > right || box.x + box.width + pad < left || box.y - pad > bottom || box.y + box.height + pad < top
  for (const boundary of boundaries) {
    // A heading may stand outside its outline (one not drawn by `boundaryAround`): it is tested on its own box.
    if (apart(boundary) && (!boundary.heading || apart(boundary.heading))) continue
    if (!respects(samples, boundary, own.has(boundary))) return false
  }
  return true
}

/** One boundary's part of `respectsBoundaries`. */
function respects(samples: readonly Point[], boundary: ArrowBoundary, own: boolean): boolean {
  const {heading} = boundary
  if (heading && samples.some(point => holds(heading, point, boundaryGutter / 2))) return false
  if (!own && samples.some(point => holds(boundary, point, -1))) return false
  let run = 0
  for (const [index, b] of samples.entries()) {
    const a = samples[index - 1]
    if (!a) continue
    if (holds(boundary, a) !== holds(boundary, b) && nearCorner({x: (a.x + b.x) / 2, y: (a.y + b.y) / 2}, boundary)) return false
    run = runsAlong(a, b, boundary) ? run + Math.hypot(b.x - a.x, b.y - a.y) : 0
    if (run > alongLimit) return false
  }
  return true
}
