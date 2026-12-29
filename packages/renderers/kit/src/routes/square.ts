/*
 * Square routes: runs across and along the page joined by turns, as the kit draws an orthogonal course (`smoothRoute`,
 * its jogs one clean S each, or `roundedSpline`, its corners quarter turns), read back as the corners of that course.
 * A move carries such a route by its corners and draws every frame between the kit's standard way (`squareSpline`),
 * its narrow jogs as the route draws them at rest, so a run stays a run and a turn a quarter turn: no blend of its
 * curves ever cuts a corner into a diagonal, and no jog changes shape as the move leaves or reaches the route at rest.
 */
import type {Point} from '../edge-arrows.js'
import {roundedSpline} from '../layout/geometry.js'
import {interpolateSpline, type Spline} from '../splines.js'
import {smoothRoute} from './smooth.js'
import {axisOf, courseOf, draws, unit} from './course.js'
import {endsWithLeadIn, squareSpline} from './square-drawing.js'
import {noteDrawnSquare} from './drawn-square.js'
import {arrowHeadReach} from '../arrowhead.js'
import {cornerFidelity} from '../constants.js'

/** A square route as its course: the corners it rounds (its start and end first and last), and how the kit draws them. */
export interface SquareRoute {
  /** Its start, where each pair of runs meets (a jog's two corners), and its end; runs alternate across and along. */
  corners: readonly Point[]
  /**
   * Draws a course with these corners the kit's standard way (`squareSpline`), its jogs as this route's own drawing
   * (`drawing`) draws them at rest, its arrowhead's lead-in `lead` long (this route's own, unless given): how a moving
   * route is drawn in every frame between where it rests.
   */
  draw: (corners: readonly Point[], lead?: number) => Spline
  /** How long the arrowhead's straight lead-in at its end is: the kit's `arrowHeadReach`, or none. */
  lead: number
  /**
   * Which of the kit's drawings (`smoothRoute` or `roundedSpline`) draws the route itself at rest, or `blended` for a
   * frame of a move between two routes drawn differently (`drawBetween`).
   */
  drawing: string
}

/** The way a course's first run heads, as `smoothRoute`'s axis: along it, every later run along the axis goes forward. */
const firstHeading = (corners: readonly Point[]): Point | undefined => {
  const [start, next] = corners
  return start && next ? unit(start, next) : undefined
}

/** Each way the kit draws an orthogonal course, by name: as its routes are laid out, and as boxes' arrows are. */
const drawings: Record<string, (corners: readonly Point[]) => Spline | undefined> = {
  smooth: corners => {
    const axis = firstHeading(corners)
    return axis && axisOf(axis) ? smoothRoute(corners, axis) : undefined
  },
  'smooth-unled': corners => {
    const axis = firstHeading(corners)
    return axis && axisOf(axis) ? smoothRoute(corners, axis, {lead: false}) : undefined
  },
  rounded: corners => roundedSpline(corners),
  // A frame of a move, drawn the standard way, and copied (moved with the view, say).
  standard: corners => squareSpline(corners, arrowHeadReach),
  'standard-unled': corners => squareSpline(corners, 0),
}

export {isDrawnSquare} from './drawn-square.js'
export {carrySquare} from './carry-square.js'

const known = new WeakMap<Spline, SquareRoute | null>()

/**
 * A route as its square course (see `SquareRoute`), when it is one the kit draws that way: its corners read back from
 * its segments, and the first of the kit's drawings of them that draws the route itself, both ways within
 * `cornerFidelity`. Undefined for any other route, such as a flowing curve. Worked out once per route.
 */
export function squareRoute(route: Spline): SquareRoute | undefined {
  if (!known.has(route)) known.set(route, readSquare(route) ?? null)
  return known.get(route) ?? undefined
}

/** Whether two chains are the same, point for point, within `cornerFidelity`: the drawing a route was made with. */
const sameSpline = (a: Spline, b: Spline) =>
  a.length === b.length &&
  a.every((point, index) => {
    const other = b[index]
    return other !== undefined && Math.abs(point.x - other.x) <= cornerFidelity && Math.abs(point.y - other.y) <= cornerFidelity
  })

function readSquare(route: Spline): SquareRoute | undefined {
  const corners = courseOf(route)
  if (!corners || corners.length < 2) return undefined
  for (const [drawing, drawOf] of Object.entries(drawings)) {
    const drawn = drawOf(corners)
    if (!drawn || !(sameSpline(drawn, route) || (draws(drawn, route) && draws(route, drawn)))) continue
    const lead = endsWithLeadIn(route) ? arrowHeadReach : 0
    return squareOf(corners, drawing, lead, (moved, at) => drawAs(drawing, moved, at))
  }
  return undefined
}

/**
 * What a frame blended from two drawings (`drawBetween`) is drawn with: that blend, as far through as its frame was. A
 * move that starts from such a frame (one that reverses a move under way) blends it into where it goes, rather than
 * holding the blend and landing on the route at rest only at its end.
 */
const blendedDrawing = 'blended'

/** The drawings that draw a narrow jog as one gentle wave (`smoothRoute`), whose moving frames draw it so too. */
const waving = new Set(['smooth', 'smooth-unled'])

/**
 * A frame of a route drawn as `drawing` at rest: its corners drawn the kit's standard way (`squareSpline`), its jogs
 * as that drawing draws them where it rests, so the frames beside the route at rest are drawn as it is.
 */
function drawAs(drawing: string, corners: readonly Point[], lead: number): Spline {
  return squareSpline(corners, lead, waving.has(drawing))
}

/**
 * A square route with these corners, drawn by `paint`: every frame it draws is noted as square and read back as its
 * course, drawn again the same way, without measuring it again.
 */
function squareOf(
  corners: readonly Point[],
  drawing: string,
  lead: number,
  paint: (moved: readonly Point[], lead: number) => Spline,
): SquareRoute {
  return {
    corners,
    drawing,
    lead,
    draw: (moved, at = lead) => {
      const frame = paint(moved, at)
      noteDrawnSquare(frame)
      known.set(frame, squareOf(moved, drawing, at, paint))
      return frame
    },
  }
}

/**
 * A frame `mix` of the way through a move from square route `a` to square route `b`, its corners where they are now
 * (`corners`): drawn as both draw their jogs at rest when they draw them alike (`drawAs`), the arrowhead's lead-in
 * growing or shrinking with the move, else `a`'s frame blended into `b`'s (always, from or to a frame that was itself
 * blended), so the move leaves as `a` rests and lands as `b` does.
 */
export function drawBetween(a: SquareRoute, b: SquareRoute, corners: readonly Point[], mix: number): Spline {
  const lead = a.lead + (b.lead - a.lead) * mix
  const blended = a.drawing === blendedDrawing || b.drawing === blendedDrawing
  if (!blended && waving.has(a.drawing) === waving.has(b.drawing)) return a.draw(corners, lead)
  const blend = (moved: readonly Point[]) => interpolateSpline(a.draw(moved), b.draw(moved), mix)
  return squareOf(corners, blendedDrawing, lead, blend).draw(corners)
}
