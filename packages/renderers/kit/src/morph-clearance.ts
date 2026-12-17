// Whether a route morphing from one drawing to another keeps clear of the cards around it in every frame of the move.
import type {Point} from './edge-arrows.js'
import {cubicPoint, type FaceBox, type Spline} from './splines.js'
import {cubicPoints, morphClearance, morphSamples, morphStep, segmentPoints} from './constants.js'

/** A card a morphing route must keep clear of. */
export interface MorphCard {
  /** Its box `mix` of the way through the move. */
  at: (mix: number) => FaceBox
  /** Whether it is drawn `mix` of the way through the move (one that isn't is never in the way); drawn throughout if absent. */
  shown?: (mix: number) => boolean
  /** The box its box sweeps over the whole move (moving and resizing steadily, the box around its two ends). */
  swept: FaceBox
  /** How far any of its edges moves over the whole move, both axes together (`boxTravel`). */
  travel: number
  /** Whether the route runs from or to it: its ports sit on its edges, so it is checked without a margin, inset instead. */
  own: boolean
}

const inside = (point: Point, box: FaceBox) =>
  point.x > box.x && point.x < box.x + box.width && point.y > box.y && point.y < box.y + box.height

/** How far apart two points are along both axes together: at least as far as the straight distance. */
export const pointTravel = (a: Point, b: Point): number => Math.abs(b.x - a.x) + Math.abs(b.y - a.y)

/** How far any edge of a box moves, both axes together, from `a` to `b`: its corner's move and its change of size. */
export const boxTravel = (a: FaceBox, b: FaceBox): number => pointTravel(a, b) + Math.abs(b.width - a.width) + Math.abs(b.height - a.height)

/** A box `mix` of the way from `a` to `b`. */
export const lerpBox = (a: FaceBox, b: FaceBox, mix: number): FaceBox => ({
  x: a.x + (b.x - a.x) * mix,
  y: a.y + (b.y - a.y) * mix,
  width: a.width + (b.width - a.width) * mix,
  height: a.height + (b.height - a.height) * mix,
})

/** The box around two boxes: what a box moving and resizing steadily from one to the other sweeps. */
export const boxAround = (a: FaceBox, b: FaceBox): FaceBox => {
  const [x, y] = [Math.min(a.x, b.x), Math.min(a.y, b.y)]
  return {x, y, width: Math.max(a.x + a.width, b.x + b.width) - x, height: Math.max(a.y + a.height, b.y + b.height) - y}
}

/** The box around a spline's points and handles, which holds the whole curve. */
function hullOf(spline: Spline): FaceBox {
  const xs = spline.map(point => point.x),
    ys = spline.map(point => point.y)
  const [x, y] = [Math.min(...xs), Math.min(...ys)]
  return {x, y, width: Math.max(...xs) - x, height: Math.max(...ys) - y}
}

/**
 * Whether two boxes meet, touching included: a card a route's hull doesn't reach can't hold any of it, and one it only
 * touches is still sampled against, so rounding never culls a card that should be checked.
 */
const overlaps = (a: FaceBox, b: FaceBox) => a.x <= b.x + b.width && b.x <= a.x + a.width && a.y <= b.y + b.height && b.y <= a.y + a.height

/** A box grown by `margin` on every side (shrunk, when it is negative, never past its middle). */
function grown(box: FaceBox, margin: number): FaceBox {
  const width = Math.max(0, box.width + 2 * margin),
    height = Math.max(0, box.height + 2 * margin)
  return {x: box.x + (box.width - width) / 2, y: box.y + (box.height - height) / 2, width, height}
}

/**
 * Whether every frame of a morph (`route`, the drawing `mix` of the way through the move) keeps it out of every card
 * drawn then.
 *
 * Frames are checked so closely that no point of the route moves more than `morphStep` relative to any card between
 * two checks (`routeTravel` is how far any of its control points moves over the whole move, each moving steadily from
 * one end to the other), and each checked route is sampled at most `morphStep` apart along its length. So every point
 * the route passes through between two checks lies within `morphStep` of a sampled point; a check that keeps the
 * sampled points that far from every card therefore keeps the whole move clear, corners included, however long it is.
 * The route's own two cards are checked inset by `morphClearance` instead: its ports sit on their edges and move with
 * them. Only cards the route's hull reaches are sampled against.
 *
 * @example
 * ```ts
 * const clear = morphStaysClear(mix => interpolateSpline(a, b, mix), splineTravel(a, b), cards)
 * ```
 */
export function morphStaysClear(route: (mix: number) => Spline, routeTravel: number, cards: readonly MorphCard[]): boolean {
  // Where the route goes over the move, read as closely as its own travel needs; only cards whose sweep meets it (grown
  // by `morphStep`, which covers the route between two reads) can come near it, and only their travel sets the pace.
  const coarse = Math.max(morphSamples, Math.ceil(routeTravel / morphStep))
  let reach: FaceBox | undefined
  for (let sample = 0; sample <= coarse; sample++) {
    const hull = hullOf(route(sample / coarse))
    reach = reach ? boxAround(reach, hull) : hull
  }
  if (!reach) return true
  const around = grown(reach, morphStep)
  const near = cards.filter(card => overlaps(grown(card.swept, morphStep), around))
  if (!near.length) return true
  const cardTravel = Math.max(0, ...near.map(card => card.travel))
  const samples = Math.max(morphSamples, Math.ceil((routeTravel + cardTravel) / morphStep))
  for (let sample = 1; sample < samples; sample++) {
    const mix = sample / samples
    const spline = route(mix)
    const hull = hullOf(spline)
    const met = near.flatMap(card => {
      const checked = grown(card.at(mix), card.own ? -morphClearance : morphStep)
      return overlaps(checked, hull) && (card.shown?.(mix) ?? true) ? [checked] : []
    })
    if (met.length && entersAny(spline, met)) return false
  }
  return true
}

/**
 * Whether a spline, sampled at most `morphStep` apart, has a point inside any of `boxes`: each cubic segment is sampled
 * only against the boxes its own hull reaches.
 */
function entersAny(spline: Spline, boxes: readonly FaceBox[]): boolean {
  for (let index = 0; index + segmentPoints < spline.length; index += segmentPoints) {
    const segment = spline.slice(index, index + cubicPoints)
    const [p0, c1, c2, p1] = segment
    if (!p0 || !c1 || !c2 || !p1) continue
    const hull = hullOf(segment)
    const reached = boxes.filter(box => overlaps(box, hull))
    if (!reached.length) continue
    const length = Math.hypot(c1.x - p0.x, c1.y - p0.y) + Math.hypot(c2.x - c1.x, c2.y - c1.y) + Math.hypot(p1.x - c2.x, p1.y - c2.y)
    const count = Math.max(1, Math.ceil(length / morphStep))
    for (let step = 0; step <= count; step++) {
      const point = cubicPoint(p0, c1, c2, p1, step / count)
      if (reached.some(box => inside(point, box))) return true
    }
  }
  return false
}
