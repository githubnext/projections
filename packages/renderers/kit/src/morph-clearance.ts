// Whether a route morphing from one drawing to another keeps clear of the cards around it in every frame of the move.
import type {Point} from './edge-arrows.js'
import {sampleSpline, type FaceBox, type Spline} from './splines.js'
import {morphClearance, morphSamples, morphStep} from './constants.js'

/** A card a morphing route must keep clear of. */
export interface MorphCard {
  /** Its box `mix` of the way through the move, or undefined while it isn't drawn (it is never in the way then). */
  at: (mix: number) => FaceBox | undefined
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
  const cardTravel = Math.max(0, ...cards.map(card => card.travel))
  const samples = Math.max(morphSamples, Math.ceil((routeTravel + cardTravel) / morphStep))
  for (let sample = 1; sample < samples; sample++) {
    const mix = sample / samples
    const spline = route(mix)
    const hull = hullOf(spline)
    const near = cards.flatMap(card => {
      const box = card.at(mix)
      const checked = box && grown(box, card.own ? -morphClearance : morphStep)
      return checked && overlaps(checked, hull) ? [checked] : []
    })
    if (near.length && sampleSpline(spline, morphStep).some(point => near.some(box => inside(point, box)))) return false
  }
  return true
}
