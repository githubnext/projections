/*
 * Square routes: runs across and along the page joined by turns, as the kit draws an orthogonal course (`smoothRoute`,
 * its jogs one clean S each, or `roundedSpline`, its corners quarter turns), read back as the corners of that course.
 * A move carries such a route by its corners and draws every frame between as the route is drawn at rest, so a run
 * stays a run and a jog keeps its shape: no blend of its curves ever cuts a corner into a diagonal, and the move's
 * first and last frames are the routes at rest, never another drawing of them.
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
   * Draws a course with these corners as this route is drawn at rest (`drawing`), its arrowhead's lead-in `lead` long
   * (this route's own, unless given): how a moving route is drawn in every frame between where it rests. Where that
   * drawing can't draw them so, they are drawn the kit's standard way (`squareSpline`).
   */
  draw: (corners: readonly Point[], lead?: number) => Spline
  /** How long the arrowhead's straight lead-in at its end is: the kit's `arrowHeadReach`, or none. */
  lead: number
  /** Which of the kit's drawings (`smoothRoute` or `roundedSpline`) draws the route itself at rest. */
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
    return squareOf(corners, drawing, lead, (moved, at) => drawAs(drawing, lead, moved, at))
  }
  return undefined
}

/**
 * A course drawn as `drawing` draws it, when that drawing ends with a lead-in `lead` long (`own`, the one the route at
 * rest has) and can draw it: so a route moves as it rests. Otherwise (a lead-in growing or shrinking, a course that
 * doubles back) the kit's standard way.
 */
function drawAs(drawing: string, own: number, corners: readonly Point[], lead: number): Spline {
  const drawn = lead === own ? drawings[drawing]?.(corners) : undefined
  return drawn ?? squareSpline(corners, lead)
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
 * (`corners`): drawn as both are drawn at rest when they are drawn alike, else `a`'s drawing of them blended into
 * `b`'s, so the move leaves exactly as `a` rests and lands exactly as `b` does, whatever each was drawn with.
 */
export function drawBetween(a: SquareRoute, b: SquareRoute, corners: readonly Point[], mix: number): Spline {
  if (a.drawing === b.drawing && a.lead === b.lead) return a.draw(corners)
  const blend = (moved: readonly Point[]) => interpolateSpline(a.draw(moved), b.draw(moved), mix)
  const lead = a.lead + (b.lead - a.lead) * mix
  return squareOf(corners, a.drawing, lead, blend).draw(corners)
}
