// What routing counts as one: one port, one trunk, routes drawn alike, runs on one another. Every pass asks here, so a
// concept has one definition, and each call site's rounding is a named function rather than a key built inline.
import type {Point} from '../../edge-arrows.js'
import {samePoint} from '../../tolerance.js'
import {hidingOverlap, pixelTolerance, portTolerance} from '../../constants.js'
import type {Segment} from './context.js'

/** A port as a key: its point rounded to a tenth of a layout unit, so routes leaving one port share it. */
export function portKey(point: Point): string {
  return `${point.x.toFixed(1)},${point.y.toFixed(1)}`
}

/** A trunk as a key: its port (`portKey`) and the way its routes turn (`sign`, -1 or 1), whatever gap they turn in. */
export function trunkKey(start: Point, sign: number): string {
  return `${portKey(start)},${sign}`
}

/** A trunk turning at one place as a key: `trunkKey` and where its run is along the axis, to the nearest unit. */
export function placedTrunkKey(start: Point, sign: number, along: number): string {
  return `${trunkKey(start, sign)},${along.toFixed(0)}`
}

/** Whether two routes leave one port: their starts are the same point (`samePoint`, within `pixelTolerance`). */
export const samePort: (a: Point, b: Point) => boolean = samePoint

/** A route's trunk as compared point by point (see `sameTrunk`): where it leaves, the way it turns, where its run is. */
export interface TrunkPlace {
  start: Point
  sign: number
  /** Where its run crosses the gap, along the axis. */
  run: number
}

/** Whether two routes are one trunk: one port (`samePort`), one way, and runs within `pixelTolerance` of each other. */
export function sameTrunk(a: TrunkPlace, b: TrunkPlace): boolean {
  return samePort(a.start, b.start) && a.sign === b.sign && Math.abs(a.run - b.run) < pixelTolerance
}

/** Whether a route that begins at `first` still leaves from `port`: within `portTolerance` of it (see `keepsPort`). */
export function leavesPort(first: Point, port: Point): boolean {
  return Math.hypot(first.x - port.x, first.y - port.y) <= portTolerance
}

/** How a route is drawn (`Segment.bundle`), as a key: routes with one key are drawn alike in both modes. */
export function drawnAs(segment: Pick<Segment, 'bundle'>): string {
  return segment.bundle ?? ''
}

/** Whether two routes are drawn differently (`drawnAs`): one lying on the other hides a line. */
export function drawnDifferently(a: Pick<Segment, 'bundle'>, b: Pick<Segment, 'bundle'>): boolean {
  return drawnAs(a) !== drawnAs(b)
}

/**
 * How a segment's bundle (`Segment.bundle`) is drawn in the diff and in the animation: `diff/own`, or one way in both,
 * each with how the renderer draws it in both (after `|`, such as its kind's color).
 */
function drawings(segment: Pick<Segment, 'bundle'>): readonly [string, string] {
  const [change = 'unchanged', look = ''] = (segment.bundle ?? 'unchanged').split('|')
  const [diff = change, own = diff] = change.split('/')
  return [`${diff}|${look}`, `${own}|${look}`]
}

/** Whether two routes are drawn alike in either mode: a crossing between them reads as one line crossing itself. */
export function drawnAlikeSomewhere(a: Pick<Segment, 'bundle'>, b: Pick<Segment, 'bundle'>): boolean {
  const [p, q] = [drawings(a), drawings(b)]
  return p[0] === q[0] || p[1] === q[1]
}

/** A stretch of a line, between two distances along it. */
export interface Span {
  low: number
  high: number
}

/** The span between two distances, whichever comes first. */
export function spanBetween(a: number, b: number): Span {
  return {low: Math.min(a, b), high: Math.max(a, b)}
}

/** Whether two parallel runs' spans overlap by more than `hidingOverlap`: near enough, one lies on the other. */
export function spansOverlap(a: Span, b: Span): boolean {
  return Math.min(a.high, b.high) - Math.max(a.low, b.low) > hidingOverlap
}
