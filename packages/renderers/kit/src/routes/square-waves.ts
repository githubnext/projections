// The narrow jogs of a square course a moving route's frame draws as `smoothRoute` draws them at rest: one gentle wave.
import type {Point} from '../edge-arrows.js'
import {lineSpline, type Spline} from '../splines.js'
import {sBend, sTurn} from './s-bend.js'
import {cubicPoints, layoutEpsilon, onAxisTolerance, routeRadius, segmentPoints} from '../constants.js'
import {waveQuarterMargin} from '../constants/square-routes.js'

const length = (a: Point, b: Point) => Math.hypot(b.x - a.x, b.y - a.y)

/** The point `distance` from `from` toward `to`. */
const toward = (from: Point, to: Point, distance: number): Point => {
  const span = length(from, to)
  return span > layoutEpsilon ? {x: from.x + ((to.x - from.x) * distance) / span, y: from.y + ((to.y - from.y) * distance) / span} : from
}

/** The unit vector from one point to another, or undefined where they meet. */
const heading = (from: Point, to: Point): Point | undefined => {
  const span = length(from, to)
  return span > layoutEpsilon ? {x: (to.x - from.x) / span, y: (to.y - from.y) / span} : undefined
}

const sameWay = (a: Point | undefined, b: Point) => a !== undefined && a.x * b.x + a.y * b.y > 1 - onAxisTolerance
const square = (a: Point | undefined, b: Point) => a !== undefined && Math.abs(a.x * b.x + a.y * b.y) < onAxisTolerance

/** The four corners of a jog: the run before it starts, the jog's two turns, and the run after it ends. */
type Jog = readonly [Point, Point, Point, Point]

/** Where a jog's S runs: from `half` before its first turn to `half` after its second, along the way the course heads. */
function waveCourse([before, first, second, after]: Jog, half: number) {
  return {from: toward(first, before, half), to: toward(second, after, half), forward: heading(before, first)}
}

/**
 * The jogs of a course (`points`, its runs `legs` long, the last holding `reach` of lead-in) that `smoothRoute` draws
 * as one gentle wave rather than two quarter turns: a run across the course's first heading, between two runs on along
 * it, narrow enough for the room the runs either side leave that its S (`sTurn`) turns clearly less than a quarter
 * (`waveQuarterMargin`). Keyed by the jog's first turn, each with how far the wave reaches along the runs either side,
 * by `smoothRoute`'s rule: all of an end run, half of one between jogs, and no more than `routeRadius`.
 */
export function wavesOf(points: readonly Point[], legs: readonly number[], reach: number): Map<number, number> {
  const waves = new Map<number, number>()
  const [start, next] = points
  const forward = start && next ? heading(start, next) : undefined
  if (!forward) return waves
  const last = legs.length - 1
  const room = (leg: number) => {
    const span = legs[leg] ?? 0
    if (leg === last) return Math.max(0, span - reach)
    if (leg === 0) return span
    return span / 2
  }
  let turn = 0
  while (turn + 2 <= last) {
    const jog = points.slice(turn, turn + cubicPoints)
    const half = Math.min(routeRadius, room(turn), room(turn + 2))
    if (isJog(jog, forward) && wavesAt(jog, half)) {
      waves.set(turn, half)
      turn += 2
    } else turn += 1
  }
  return waves
}

/** Whether four corners are a jog across the course's way (`forward`): on along it, across it, and on along it again. */
function isJog(corners: readonly Point[], forward: Point): corners is Jog {
  const [a, b, c, d] = corners
  if (!a || !b || !c || !d) return false
  return sameWay(heading(a, b), forward) && sameWay(heading(c, d), forward) && square(heading(b, c), forward)
}

/** Whether `smoothRoute` draws a jog as a wave: an S its room (`half` either side) holds, turning clearly less than a quarter. */
function wavesAt(jog: Jog, half: number): boolean {
  const {from, to, forward} = waveCourse(jog, half)
  const shape = forward ? sTurn(from, to, forward, {lead: false, band: [0, 2 * half]}) : undefined
  return shape !== undefined && shape !== null && shape.angle < Math.PI / 2 - waveQuarterMargin
}

/** Whether a cubic segment is straight: both handles on the line between its ends. */
function straight([p, c1, c2, q]: readonly Point[]): boolean {
  if (!p || !c1 || !c2 || !q) return false
  const span = length(p, q)
  const off = (point: Point) => Math.abs((point.x - p.x) * (q.y - p.y) - (point.y - p.y) * (q.x - p.x)) / span
  return span > layoutEpsilon && off(c1) <= onAxisTolerance && off(c2) <= onAxisTolerance
}

/**
 * A jog's wave (`wavesOf`, reaching `half` along either side) as `smoothRoute` draws it, without the straight stubs at
 * its ends, and where its turns begin and end: the runs either side are drawn on to them, so no stub shorter than a
 * turn sits apart between a run and a turn.
 */
export function drawWave(jog: Jog, half: number): {turns: Spline; enter: Point; leave: Point} {
  const {from, to, forward} = waveCourse(jog, half)
  const bend = (forward ? sBend(from, to, forward, {lead: false, band: [0, 2 * half]}) : undefined) ?? lineSpline(from, to)
  let turns = bend
  if (turns.length > cubicPoints && straight(turns.slice(0, cubicPoints))) turns = turns.slice(segmentPoints)
  if (turns.length > cubicPoints && straight(turns.slice(-cubicPoints))) turns = turns.slice(0, -segmentPoints)
  return {turns, enter: turns[0] ?? from, leave: turns.at(-1) ?? to}
}
