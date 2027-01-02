// The narrow jogs of a square course a moving route's frame draws as `smoothRoute` draws them at rest: one gentle wave.
import type {Point} from '../edge-arrows.js'
import {lineSpline, type Spline} from '../splines.js'
import {add} from './vector.js'
import {arcAngleParts, arcHandleFactor, cubicPoints, layoutEpsilon, onAxisTolerance, routeRadius} from '../constants.js'
import {waveLeastShift, waveQuarterMargin} from '../constants/square-routes.js'

const length = (a: Point, b: Point) => Math.hypot(b.x - a.x, b.y - a.y)

/** The unit vector from one point to another, or undefined where they meet. */
const heading = (from: Point, to: Point): Point | undefined => {
  const span = length(from, to)
  return span > layoutEpsilon ? {x: (to.x - from.x) / span, y: (to.y - from.y) / span} : undefined
}

const sameWay = (a: Point | undefined, b: Point) => a !== undefined && a.x * b.x + a.y * b.y > 1 - onAxisTolerance
const square = (a: Point | undefined, b: Point) => a !== undefined && Math.abs(a.x * b.x + a.y * b.y) < onAxisTolerance

/** A jog drawn as a wave: the room it has along the runs either side, and how far its turns reach into it. */
export interface Wave {
  half: number
  along: number
}

/** The four corners of a jog: the run before it starts, the jog's two turns, and the run after it ends. */
type Jog = readonly [Point, Point, Point, Point]

/**
 * The two arcs of a jog's wave with `half` of room along either side, as `smoothRoute`'s S draws them (`sTurn` with that
 * band): of radius `half`, each turning as far as takes it half the jog across, a quarter turn at most. Undefined where
 * the jog has no way across or along.
 */
function waveArcs([before, first, second]: Jog, half: number): {radius: number; angle: number; forward: Point; side: Point} | undefined {
  const [forward, side] = [heading(before, first), heading(first, second)]
  if (!forward || !side || half <= 0) return undefined
  const across = length(first, second)
  const angle = across >= 2 * half ? Math.PI / 2 : Math.acos(1 - across / (2 * half))
  return {radius: half, angle, forward, side}
}

/**
 * The jogs of a course (`points`, its runs `legs` long, the last holding `reach` of lead-in) that `smoothRoute` draws
 * as one gentle wave rather than two quarter turns: a run across the course's first heading, between two runs on along
 * it, at least `waveLeastShift` wide and narrow enough for the room it takes (`waveRoom`) that its arcs (`waveArcs`) turn
 * clearly less than a quarter (`waveQuarterMargin`). Keyed by the jog's first turn, each with the room it has along the runs either side, by
 * `smoothRoute`'s rule (`half`: all of an end run, half of one between jogs, and no more than `routeRadius`), and how
 * far its turns reach into that room (`along`), which the turns beside it leave it.
 */
export function wavesOf(points: readonly Point[], legs: readonly number[], reach: number): Map<number, Wave> {
  const waves = new Map<number, Wave>()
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
    const corners = points.slice(turn, turn + cubicPoints)
    const jog = isJog(corners, forward) ? corners : undefined
    const half = jog ? waveRoom(jog, Math.min(routeRadius, room(turn), room(turn + 2))) : undefined
    const along = jog && half !== undefined ? waveReach(jog, half) : undefined
    if (half !== undefined && along !== undefined) {
      waves.set(turn, {half, along})
      turn += 2
    } else turn += 1
  }
  return waves
}

/**
 * The room a jog's wave takes along the runs either side (`room`, as `smoothRoute` gives it), eased in from the jog's
 * least shift (`waveLeastShift`): from half the shift there, where its S is the two quarter turns the kit draws a jog
 * that narrow with, to all its room at twice that. So the room the turns beside it are left never jumps as a moving
 * jog widens past the least. Undefined for a jog narrower than the least.
 */
function waveRoom([, first, second]: Jog, room: number): number | undefined {
  const shift = Math.hypot(second.x - first.x, second.y - first.y)
  if (shift < waveLeastShift) return undefined
  const share = Math.min(1, (shift - waveLeastShift) / waveLeastShift)
  return Math.min(room, shift / 2 + (room - shift / 2) * share)
}

/** Whether four corners are a jog across the course's way (`forward`): on along it, across it, and on along it again. */
function isJog(corners: readonly Point[], forward: Point): corners is Jog {
  const [a, b, c, d] = corners
  if (!a || !b || !c || !d) return false
  return sameWay(heading(a, b), forward) && sameWay(heading(c, d), forward) && square(heading(b, c), forward)
}

/**
 * How far along either side of a jog its wave's turns reach, where `smoothRoute` draws it as one: an S its room
 * (`half` either side) holds, turning clearly less than a quarter. Undefined where it draws two quarter turns.
 */
function waveReach(jog: Jog, half: number): number | undefined {
  const arcs = waveArcs(jog, half)
  if (!arcs || arcs.angle >= Math.PI / 2 - waveQuarterMargin) return undefined
  return arcs.radius * Math.sin(arcs.angle)
}

/**
 * A jog's wave (`wavesOf`, with `half` of room along either side) as `smoothRoute` draws it: two arcs of the radius and
 * angle its S takes (`waveArcs`) that meet halfway across the jog, without the straight stubs either side of them, and
 * where they begin and end, so the runs either side are drawn on to them. Drawn whole even where `sBend` would take a
 * stub under half a unit into one arc, so the two arcs always match.
 */
export function drawWave(jog: Jog, half: number): {turns: Spline; enter: Point; leave: Point} {
  const [, first, second] = jog
  const arcs = waveArcs(jog, half)
  if (!arcs) return {turns: lineSpline(first, second), enter: first, leave: second}
  const {radius, angle, forward, side} = arcs
  const reach = radius * Math.sin(angle)
  const enter = add(first, forward, -reach),
    leave = add(second, forward, reach)
  const middle = {x: (first.x + second.x) / 2, y: (first.y + second.y) / 2}
  const way = add({x: forward.x * Math.cos(angle), y: forward.y * Math.cos(angle)}, side, Math.sin(angle))
  const handle = arcHandleFactor * Math.tan(angle / arcAngleParts) * radius
  const turns = [
    enter,
    add(enter, forward, handle),
    add(middle, way, -handle),
    middle,
    add(middle, way, handle),
    add(leave, forward, -handle),
    leave,
  ]
  return {turns, enter, leave}
}
