// A square route carried with its cards: run by run, so it stays square and attached to both.
import type {Point} from '../edge-arrows.js'
import type {Spline} from '../splines.js'
import type {SquareRoute} from './square.js'
import {axisOf, unit} from './course.js'
import {arrowHeadReach} from '../arrowhead.js'
import {freeEndRuns, positionTolerance, routeRadius} from '../constants.js'

const shifted = (point: Point, by: Point): Point => ({x: point.x + by.x, y: point.y + by.y})

/**
 * A square route carried with its cards, `source` and `target` away from where it was drawn: every run moves square to
 * itself, the first with its source and the last with its target and those between by their place along the course, so
 * every corner stays where its two runs meet and the route stays square, attached to both cards. A course of one
 * straight run whose ends move apart across it jogs halfway along.
 */
export function carrySquare(square: SquareRoute, source: Point, target: Point): Spline {
  const corners = [...square.corners]
  const [start, end] = [corners[0], corners.at(-1)]
  if (!start || !end) return square.draw(corners)
  const first = axisOf(unit(start, corners[1] ?? end) ?? {x: 0, y: 0})
  if (!first) return square.draw(corners.map((corner, index) => shifted(corner, index ? target : source)))
  if (corners.length === 2) {
    const apart = first === 'y' ? Math.abs(source.x - target.x) : Math.abs(source.y - target.y)
    const middle = {x: (start.x + end.x) / 2, y: (start.y + end.y) / 2}
    if (apart > positionTolerance) corners.splice(1, 0, middle, middle)
  }
  const runs = corners.length - 1
  // How far each run moves: the first with the source, the last with the target, those between by their place.
  const shiftOf = (run: number): Point => {
    const share = runs > 1 ? run / (runs - 1) : 0
    return {x: source.x + (target.x - source.x) * share, y: source.y + (target.y - source.y) * share}
  }
  // Runs alternate across and along from the first: a run along the page (`y`) moves across, and one across moves down.
  const runsAlong = (run: number) => (run % 2 === 0) === (first === 'y')
  const moved = corners.map((corner, index) => {
    if (index === 0) return shifted(corner, source)
    if (index === runs) return shifted(corner, target)
    // A corner sits where the run before it and the run after it meet: each moves it square to itself.
    const [upright, level] = runsAlong(index - 1) ? [index - 1, index] : [index, index - 1]
    return {x: corner.x + shiftOf(upright).x, y: corner.y + shiftOf(level).y}
  })
  // The runs at the ends keep their way: one carried past its card's face would leave or reach it through the card.
  const axisOfLeg = (leg: number) => (runsAlong(leg) ? 'y' : 'x')
  const ends = [
    {leg: 0, axis: axisOfLeg(0), least: routeRadius},
    {leg: runs - 1, axis: axisOfLeg(runs - 1), least: routeRadius + arrowHeadReach},
  ] as const
  const [fromSource, intoTarget] = ends
  keepWay(moved, corners, fromSource)
  keepWay(moved, corners, intoTarget)
  // With three runs both ends move the middle one: where the target's undid the source's, it splits in two.
  const undone = runs === freeEndRuns ? keptAt(moved, corners, fromSource) : undefined
  const middle = moved[1]?.[fromSource.axis]
  if (undone !== undefined && middle !== undefined) return square.draw(detoured(moved, fromSource.axis, undone, middle))
  return square.draw(moved)
}

/**
 * A carried course of three runs whose middle run can't keep both ends' runs heading their ways (`fromSource` and
 * `intoTarget`, where each needs it along `axis`): the middle run splits in two, one where each end needs it, joined
 * by a run between them halfway across. It grows from nothing where the two first part, so the route never jumps.
 */
function detoured(moved: readonly Point[], axis: 'x' | 'y', fromSource: number, intoTarget: number): Point[] {
  const [start, first, second, end] = moved
  if (!start || !first || !second || !end) return [...moved]
  const across = axis === 'x' ? 'y' : 'x'
  const middle = (first[across] + second[across]) / 2
  const at = (along: number, side: number): Point => (axis === 'x' ? {x: along, y: side} : {x: side, y: along})
  return [start, at(fromSource, first[across]), at(fromSource, middle), at(intoTarget, middle), at(intoTarget, second[across]), end]
}

/**
 * Where along `axis` the run beside the end run `leg` must sit to keep that run heading the way it did, at least `least`
 * long (or as long as it was, if shorter), when the course as carried (`moved`) has it elsewhere: undefined when it
 * already does, or the course has fewer than three runs (no run beside an end is free to move).
 */
function keptAt(
  moved: readonly Point[],
  corners: readonly Point[],
  {leg, axis, least}: {leg: number; axis: 'x' | 'y'; least: number},
): number | undefined {
  const runs = moved.length - 1
  if (runs < freeEndRuns) return undefined
  const atEnd = leg === 0 ? 0 : runs
  const [end, inner] = [corners[atEnd], corners[leg === 0 ? 1 : runs - 1]]
  const [endNow, innerNow] = [moved[atEnd], moved[leg === 0 ? 1 : runs - 1]]
  if (!end || !inner || !endNow || !innerNow) return undefined
  const way = Math.sign(inner[axis] - end[axis])
  const room = Math.min(Math.abs(inner[axis] - end[axis]), least)
  if (!way || (innerNow[axis] - endNow[axis]) * way >= room) return undefined
  return endNow[axis] + way * room
}

/**
 * Keeps the run `leg` of a carried course (`moved`, its corners as drawn before, `corners`) heading the way it did, at
 * least `least` long (or as long as it was, if shorter), by moving the run beside it along `axis`: so a route never
 * leaves or reaches a card through it. The first run moves the second; the last moves the one before it. A course of
 * fewer than three runs has no run beside an end free to move.
 */
function keepWay(moved: Point[], corners: readonly Point[], {leg, axis, least}: {leg: number; axis: 'x' | 'y'; least: number}) {
  const kept = keptAt(moved, corners, {leg, axis, least})
  if (kept === undefined) return
  const runs = moved.length - 1
  // The run beside the end: its two corners share this coordinate.
  for (const index of leg === 0 ? [1, 2] : [runs - 1, runs - 2]) {
    const point = moved[index]
    if (point) moved[index] = {...point, [axis]: kept}
  }
}
