// Routes between two layouts: interpolated, held as one S, or straight between faces.
import type {Point} from '../edge-arrows.js'
import type {GraphLayout} from '../layout.js'
import {arrowHeadReach} from '../arrowhead.js'
import {bendRoom, cubicPoints, layoutEpsilon, positionTolerance, redrawFade, runPoints, segmentPoints} from '../constants.js'
import {smoothstep} from '../motion.js'
import {gappedBend} from '../routes/s-bend.js'
import {interpolateSpline, lineSpline, type Spline} from '../splines.js'
import {isDrawnSquare, squareRoute} from '../routes/square.js'
import {showsAfter} from '@githubnext/projections-renderer-sdk/crossover'
import {cornerMorphs} from './corner-morph.js'
import type {RouteMorphing} from './route-pieces.js'

export function interpolate(a: number, b: number, progress: number): number {
  return a + (b - a) * progress
}

/**
 * A route that is one S in every layout that has it (`RoutePorts.bend`), as
 * that S between its cards where they are now, with its ports and bend
 * interpolated: it never stops being one clean S while its cards move.
 */
export function directRoute(
  key: string,
  from: GraphLayout,
  to: GraphLayout,
  mix: number,
  source: Point,
  target: Point,
  axis: Point,
): Spline | undefined {
  const a = from.ports.get(key),
    b = to.ports.get(key)
  const p = a ?? b,
    q = b ?? a
  if (!p?.bend || !q?.bend) return undefined
  const lerp = (u: Point, v: Point) => ({x: interpolate(u.x, v.x, mix), y: interpolate(u.y, v.y, mix)})
  const start = lerp(p.from, q.from),
    end = lerp(p.to, q.to)
  const startPoint = {x: source.x + start.x, y: source.y + start.y},
    endPoint = {x: target.x + end.x, y: target.y + end.y}
  const span = (endPoint.x - startPoint.x) * axis.x + (endPoint.y - startPoint.y) * axis.y - arrowHeadReach
  const before = interpolate(p.bend[0], q.bend[0], mix),
    after = interpolate(p.bend[1], q.bend[1], mix)
  // While cards close a gap, the bend keeps its share of the span.
  const scale = before + after > span - bendRoom ? Math.max(0, span - bendRoom) / Math.max(layoutEpsilon, before + after) : 1
  return gappedBend(startPoint, endPoint, axis, before * scale, span - after * scale, {track: interpolate(p.track ?? 0, q.track ?? 0, mix)})
}

/**
 * A route with every join made tangent-continuous: at each join between
 * segments, the two handles are turned onto one line (their lengths kept), so
 * interpolated routes never show a kink. A square route's frame (`isDrawnSquare`) is already, and is left as it is.
 */
export function smoothJoins(route: Spline): Spline {
  // A square route's frame is drawn tangent at every join; turning a long run's handle onto a short jog's would bow it.
  if (isDrawnSquare(route)) return route
  const result = [...route]
  for (let index = segmentPoints; index + 1 < result.length; index += segmentPoints) {
    const joint = result[index]!,
      before = result[index - 1]!,
      after = result[index + 1]!
    const inLength = Math.hypot(joint.x - before.x, joint.y - before.y),
      outLength = Math.hypot(after.x - joint.x, after.y - joint.y)
    if (inLength < layoutEpsilon || outLength < layoutEpsilon) continue
    // A join beside a stretch shorter than a unit has no meaningful tangent of its own: turning a long neighbour's
    // handle onto it would throw that neighbour out of shape, so the short stretch's handle turns onto the long one's.
    const chord = (from: number) =>
      Math.hypot(result[from + segmentPoints]!.x - result[from]!.x, result[from + segmentPoints]!.y - result[from]!.y)
    const shortBefore = chord(index - segmentPoints) < 1,
      shortAfter = index + segmentPoints < result.length && chord(index) < 1
    if (shortBefore && shortAfter) continue
    if (shortBefore) {
      result[index - 1] = {
        x: joint.x - ((after.x - joint.x) / outLength) * inLength,
        y: joint.y - ((after.y - joint.y) / outLength) * inLength,
      }
      continue
    }
    if (shortAfter) {
      result[index + 1] = {
        x: joint.x + ((joint.x - before.x) / inLength) * outLength,
        y: joint.y + ((joint.y - before.y) / inLength) * outLength,
      }
      continue
    }
    const direction = {
      x: (joint.x - before.x) / inLength + (after.x - joint.x) / outLength,
      y: (joint.y - before.y) / inLength + (after.y - joint.y) / outLength,
    }
    const length = Math.hypot(direction.x, direction.y)
    if (length < layoutEpsilon) continue
    const unit = {x: direction.x / length, y: direction.y / length}
    result[index - 1] = {x: joint.x - unit.x * inLength, y: joint.y - unit.y * inLength}
    result[index + 1] = {x: joint.x + unit.x * outLength, y: joint.y + unit.y * outLength}
  }
  return result
}

/** Whether a route ends with the arrowhead's straight lead-in: a last segment `arrowHeadReach` long, its handles on it. */
export function hasLeadIn(route: Spline): boolean {
  if (route.length < runPoints) return false
  const [p, c1, c2, q] = route.slice(-cubicPoints) as [Point, Point, Point, Point]
  const length = Math.hypot(q.x - p.x, q.y - p.y)
  if (Math.abs(length - arrowHeadReach) > positionTolerance) return false
  const straight = (point: Point) => Math.abs((point.x - p.x) * (q.y - p.y) - (point.y - p.y) * (q.x - p.x)) / length < positionTolerance
  return straight(c1) && straight(c2)
}

const squareMorphs = new WeakMap<Spline, WeakMap<Spline, RouteMorphing | null>>()

/**
 * The morph from one square route to another (see `squareRoute`) that carries them corner by corner (`cornerMorphs`),
 * moving their corners least: square in every frame, attached to cards whose boxes move steadily between the two
 * layouts. Undefined when either isn't square, or they aren't drawn alike or their courses don't line up.
 */
export function squareMorph(a: Spline, b: Spline): RouteMorphing | undefined {
  const known = squareMorphs.get(a)?.get(b)
  if (known !== undefined) return known ?? undefined
  const found = cornerMorphs(a, b).reduce<RouteMorphing | undefined>(
    (best, morph) => (best && best.travel <= morph.travel ? best : morph),
    undefined,
  )
  const row = squareMorphs.get(a) ?? new WeakMap<Spline, RouteMorphing | null>()
  squareMorphs.set(a, row)
  row.set(b, found ?? null)
  return found
}

/**
 * Whether `morphRoute` morphs `a` into `b` keeping its shape: always, unless either is square (`squareRoute`); then
 * only corner by corner (`squareMorph`), since blending a square route point by point cuts its corners into
 * diagonals. Where it doesn't, draw the route again: out on `a`'s course and in on `b`'s, each carried with its cards
 * (`followEndpoints`), at `redrawPresence`.
 */
export function routesMorph(a: Spline, b: Spline): boolean {
  return a === b || squareMorph(a, b) !== undefined || (!squareRoute(a) && !squareRoute(b))
}

/**
 * Morphs one route into another. A square route (`squareRoute`) is never blended point by point: it moves corner by
 * corner (`squareMorph`), or, where it can't, is drawn as `a` until halfway and as `b` after (a caller that can fade
 * redraws it instead; see `routesMorph`). Two routes that both end with the arrowhead's straight lead-in morph their
 * bodies by position along them and the lead-ins separately, so the route still runs straight into its arrowhead in
 * every frame.
 */
export function morphRoute(a: Spline, b: Spline, mix: number): Spline {
  if (a === b) return a
  const square = squareMorph(a, b)
  if (square) return square.at(mix)
  if (squareRoute(a) || squareRoute(b)) return showsAfter(mix) ? b : a
  if (!hasLeadIn(a) || !hasLeadIn(b)) return interpolateSpline(a, b, mix)
  const body = interpolateSpline(a.slice(0, -segmentPoints), b.slice(0, -segmentPoints), mix)
  const tail = a.slice(-segmentPoints).map((point, index) => ({
    x: interpolate(point.x, b.at(index - segmentPoints)!.x, mix),
    y: interpolate(point.y, b.at(index - segmentPoints)!.y, mix),
  }))
  return [...body, ...tail]
}

/**
 * A redrawn route fades out on its old course, is absent mid-move, and fades in on its new one: what a renderer draws
 * for a route no morph carries clear of the cards (see `morphStaysClear`).
 */
export function redrawPresence(mix: number): number {
  return showsAfter(mix)
    ? smoothstep(Math.max(0, (mix - redrawFade.inFrom) / redrawFade.share))
    : 1 - smoothstep(Math.min(1, mix / redrawFade.share))
}

/** A straight route between the facing sides of two cards, for a relationship no layout placed. */
export function faceToFace(a: Point, aSize: {width: number; height: number}, b: Point, bSize: {width: number; height: number}): Spline {
  const exit = (center: Point, size: {width: number; height: number}, toward: Point): Point => {
    const dx = toward.x - center.x,
      dy = toward.y - center.y
    const scale = Math.min(Math.abs(size.width / 2 / dx) || Infinity, Math.abs(size.height / 2 / dy) || Infinity)
    return Number.isFinite(scale) ? {x: center.x + dx * scale, y: center.y + dy * scale} : center
  }
  return lineSpline(exit(a, aSize, b), exit(b, bSize, a))
}
