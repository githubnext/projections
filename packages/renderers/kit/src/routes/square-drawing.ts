// A square course drawn the kit's standard way: straight runs joined by quarter turns of `routeRadius`, and a narrow
// jog of a course drawn as one S (`smoothRoute`) as the same gentle wave.
import {arrowHeadReach} from '../arrowhead.js'
import type {Point} from '../edge-arrows.js'
import {joinSplines, lineSpline, type Spline} from '../splines.js'
import {drawWave, wavesOf, type Wave} from './square-waves.js'
import {
  cubicPoints,
  layoutEpsilon,
  onAxisTolerance,
  pixelTolerance,
  positionTolerance,
  quarterCircleHandle,
  routeRadius,
} from '../constants.js'

const length = (a: Point, b: Point) => Math.hypot(b.x - a.x, b.y - a.y)

const toward = (from: Point, to: Point, distance: number): Point => {
  const span = length(from, to)
  return span > layoutEpsilon ? {x: from.x + ((to.x - from.x) * distance) / span, y: from.y + ((to.y - from.y) * distance) / span} : from
}

/** Whether a route ends with the arrowhead's straight lead-in: its last segment straight and `arrowHeadReach` long. */
export function endsWithLeadIn(route: Spline): boolean {
  const [p, c1, c2, q] = route.slice(-cubicPoints)
  if (!p || !c1 || !c2 || !q || route.length <= cubicPoints) return false
  const span = length(p, q)
  if (Math.abs(span - arrowHeadReach) > pixelTolerance) return false
  const off = (point: Point) => Math.abs((point.x - p.x) * (q.y - p.y) - (point.y - p.y) * (q.x - p.x)) / span
  return off(c1) <= onAxisTolerance && off(c2) <= onAxisTolerance
}

/**
 * A course without runs too short to turn on (under `positionTolerance`): a jog that narrow is closed, the rest of the
 * course moved across by its width (a hundredth of a unit at most), and a run that then carries straight on joins the
 * one before it, so every run left is square to the page and every corner turns a quarter.
 */
function snapped(corners: readonly Point[]): Point[] {
  const points = corners.map(point => ({...point}))
  for (let index = 0; index + 1 < points.length;) {
    const [here, next] = [points[index], points[index + 1]]
    if (!here || !next || length(here, next) >= positionTolerance) {
      index++
      continue
    }
    const by = {x: here.x - next.x, y: here.y - next.y}
    for (let later = index + 1; later < points.length; later++) {
      const point = points[later]
      if (point) points[later] = {x: point.x + by.x, y: point.y + by.y}
    }
    points.splice(index + 1, 1)
    // The run before this corner and the one after it now meet head on: one run, unless it turns back.
    const [before, after] = [points[index - 1], points[index + 1]]
    const onward =
      before !== undefined &&
      after !== undefined &&
      (here.x - before.x) * (after.x - here.x) + (here.y - before.y) * (after.y - here.y) > 0 &&
      Math.abs((here.x - before.x) * (after.y - here.y) - (here.y - before.y) * (after.x - here.x)) <= positionTolerance
    if (onward) points.splice(index, 1)
    index = Math.max(0, index - 1)
  }
  return points
}

/**
 * Each corner's turn radius, for runs `legs` long (the last holding `reach` of lead-in): `routeRadius`, or less where a
 * run is too short for its turns, which then share it out so they meet: a turn kept small by its other run leaves the
 * rest of this one to the turn at its other end. The first and last runs (but the lead-in) are wholly their turn's. A
 * turn of a wave (`fixed`) takes as much of its runs as the wave reaches along them, whatever room is left.
 */
function turnRadii(legs: readonly number[], reach: number, fixed: ReadonlyMap<number, number>): number[] {
  const last = legs.length - 1
  const turns = Math.max(0, legs.length - 1)
  // Each run's room as one turn's alone: all of an end run, or half of a run between two turns to start with.
  const alone = (leg: number) => {
    const span = legs[leg] ?? 0
    return leg === last ? Math.max(0, span - reach) : span
  }
  const radii = Array.from({length: turns}, (_, turn) => {
    const [before, after] = [turn, turn + 1]
    const share = (leg: number) => (leg === 0 || leg === last ? alone(leg) : alone(leg) / 2)
    return fixed.get(turn) ?? Math.max(0, Math.min(routeRadius, share(before), share(after)))
  })
  // Then each turn takes what the turn across each of its runs leaves, until none can grow.
  for (let pass = 0; pass < turns; pass++) {
    for (let turn = 0; turn < turns; turn++) {
      if (fixed.has(turn)) continue
      const [before, after] = [turn, turn + 1]
      const left = (leg: number, neighbour: number) => alone(leg) - (radii[neighbour] ?? 0)
      const room = Math.min(before === 0 ? alone(before) : left(before, turn - 1), after === last ? alone(after) : left(after, turn + 1))
      radii[turn] = Math.max(0, Math.min(routeRadius, room))
    }
  }
  return radii
}

/**
 * A square course (its start, the corners its runs meet at, its end) drawn the kit's standard way: straight runs
 * joined by quarter turns of `routeRadius`, a turn tighter only where it uses up its room: half of a run it shares with
 * the next turn, all of the first run, or all of the last but the arrowhead's straight lead-in (`lead` long: the
 * kit's `arrowHeadReach`, none, or between while a move blends the two), drawn as a segment of its own (none, in a
 * frame whose last run is too short to hold it). So every frame of a moving route keeps the shape a route has at rest:
 * no turn bulges, slants or kinks, however short its runs grow. With `waves`, for a course `smoothRoute` drew at rest,
 * a jog narrower than its two turns is one gentle wave as `smoothRoute` draws it (`wavesOf`), so a frame of the course
 * where it rests is the route at rest, and a jog that widens past its turns turns square.
 */
export function squareSpline(corners: readonly Point[], lead: number, waves = false): Spline {
  const points = snapped(corners)
  const [start, end] = [points[0], points.at(-1)]
  if (!start || !end) return []
  const legs = points.slice(1).map((point, index) => length(points[index] ?? point, point))
  const last = legs.length - 1
  // A last run too short to hold the lead-in past its turn (a moment of a move) is turned on like any other.
  const leads = lead > 0 && (legs[last] ?? 0) > lead + positionTolerance
  const reach = leads ? lead : 0
  const waved = waves ? wavesOf(points, legs, reach) : new Map<number, Wave>()
  const fixed = new Map([...waved].flatMap(([turn, {along}]) => [[turn, along] as const, [turn + 1, along] as const]))
  const radii = turnRadii(legs, reach, fixed)
  let spline: Spline = [start]
  let cursor = start
  // Whether the last turns drawn were a wave's: the run after it and the lead-in are then drawn as one straight.
  let waving = false
  for (let index = 1; index < points.length - 1; index++) {
    const [before, corner, after] = [points[index - 1], points[index], points[index + 1]]
    if (!before || !corner || !after) continue
    const half = waved.get(index - 1)?.half
    const onward = points[index + 2]
    if (half !== undefined && onward) {
      // The jog's two turns as one S, the runs either side drawn on to where it turns.
      const {turns, enter, leave} = drawWave([before, corner, after, onward], half)
      if (length(cursor, enter) > positionTolerance) spline = joinSplines(spline, lineSpline(cursor, enter))
      spline = joinSplines(spline, turns)
      cursor = leave
      waving = true
      index++
      continue
    }
    const radius = radii[index - 1] ?? 0
    const [enter, leave] = [toward(corner, before, radius), toward(corner, after, radius)]
    if (length(cursor, enter) > positionTolerance) spline = joinSplines(spline, lineSpline(cursor, enter))
    const handle = radius * quarterCircleHandle
    spline = joinSplines(spline, [enter, toward(enter, corner, handle), toward(leave, corner, handle), leave])
    cursor = leave
    waving = false
  }
  // After a wave, the run to the lead-in and the lead-in are one straight (`arrowEnding` cuts the shaft at the head's
  // base either way): a run too short to read apart from the wave's last bend would be read as part of it.
  const finish = waving ? cursor : toward(end, cursor, reach)
  if (leads && length(cursor, finish) > positionTolerance) spline = joinSplines(spline, lineSpline(cursor, finish))
  return joinSplines(spline, lineSpline(leads ? finish : cursor, end))
}
