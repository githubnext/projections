// Scoring a corridor route: an S into a corridor, along it and an S into the port, against the routes already in place.
import {routeRadius} from '../../routes/s-bend.js'
import {smoothRoute} from '../../routes/smooth.js'
import {trackSpacing} from '../../routes/tracks.js'
import type {Point} from '../../edge-arrows.js'
import type {Spline} from '../../splines.js'
import {straightRuns} from '../geometry.js'
import type {RoutingContext, Segment} from './context.js'
import {drawnAlikeSomewhere} from './drawn.js'

/** One corridor route tried, and how it scored (lowest best). */
export interface Attempt {
  route: Spline
  score: number
  close: number
  /** Lanes of routes drawn differently that this one's lane lies on (see `corridorAttempt`). */
  hidden: number
  value: number
  crossings: number
}

/** Corridor routes for one segment along the corridor at `value`, turning at `jog` and `turn`, scored. */
export function corridorAttempt(ctx: RoutingContext, segment: Segment, own: readonly string[], first: number, last: number, end: Point) {
  const {across, at, axis, clear, crossRuns, quickCross} = ctx
  const start = segment.start
  // Routes sharing an end with this one, with their routes and ends.
  const others = ctx
    .sharingAnEnd(segment)
    .flatMap(other => (other !== segment && other.route && other.end ? [{segment: other, route: other.route, end: other.end}] : []))
  // Other routes' runs across the layers, which this one's runs keep a track away from.
  const runs = ctx.all().flatMap(other => (other !== segment && other.route ? crossRuns(other.route) : []))
  const crowded = (position: number, from: number, to: number) =>
    runs.filter(
      run =>
        Math.abs(run.along - position) < trackSpacing - 0.01 &&
        Math.min(run.high, Math.max(from, to)) - Math.max(run.low, Math.min(from, to)) > 2,
    ).length
  // Lanes along the axis of routes drawn differently: a lane on one of them hides one line under the other.
  const lanes = ctx.all().flatMap(other =>
    other !== segment && other.route && (other.bundle ?? '') !== (segment.bundle ?? '')
      ? straightRuns(other.route)
          .filter(run => Math.abs(across(run.to) - across(run.from)) < 0.01)
          .map(run => ({
            across: across(run.from),
            low: Math.min(ctx.along(run.from), ctx.along(run.to)),
            high: Math.max(ctx.along(run.from), ctx.along(run.to)),
          }))
      : [],
  )
  const hides = (value: number, from: number, to: number) =>
    lanes.filter(lane => Math.abs(lane.across - value) < trackSpacing - 0.01 && Math.min(lane.high, to) - Math.max(lane.low, from) > 2)
      .length
  // Runs across the layers of routes drawn differently: a jog or turn within half a track of one runs on its course.
  const differentRuns = ctx
    .all()
    .flatMap(other => (other !== segment && other.route && (other.bundle ?? '') !== (segment.bundle ?? '') ? crossRuns(other.route) : []))
  const onRuns = (position: number, from: number, to: number) =>
    differentRuns.filter(
      run =>
        Math.abs(run.along - position) < trackSpacing / 2 &&
        Math.min(run.high, Math.max(from, to)) - Math.max(run.low, Math.min(from, to)) > 2,
    ).length
  // An attempt that can't score below `beat` (the best so far) is dropped as soon as that is certain: each crossing
  // outweighs everything else, so counting stops at the first one too many.
  const route = (value: number, jog: number, turn: number, beat = Infinity): Attempt | undefined => {
    if (turn - jog < 2 * routeRadius) return undefined
    const course = [start, at(jog, across(start)), at(jog, value), at(turn, value), at(turn, across(end)), end]
    const smoothed = smoothRoute(course, axis, {lead: segment.lead})
    if (!smoothed || !clear(smoothed, own)) return undefined
    const close = crowded(jog, across(start), value) + crowded(turn, value, across(end))
    const hidden = hides(value, jog, turn) + onRuns(jog, across(start), value) + onRuns(turn, value, across(end))
    // A lane on another's hides a line: worse than any crossing, which leaves both lines in sight.
    const base =
      hidden * 1e8 +
      close * 1e3 +
      Math.abs(value - across(start)) +
      Math.abs(value - across(end)) +
      Math.abs(jog - first) +
      Math.abs(turn - last)
    // Clear of rounding: only an attempt certain to lose is dropped. A crossing of a route drawn alike in either mode
    // reads as one line crossing itself: worse even than a hidden line.
    const loses = (count: number, alike: number) => alike * 1e9 + count * 1e6 + base > beat + 1
    let crossings = 0,
      alikeCrossings = 0
    for (let index = 0; index < others.length; index++) {
      if (loses(crossings, alikeCrossings)) return undefined
      const other = others[index]
      if (!other) continue
      const fromHere = other.segment.from === segment.from
      if (quickCross(smoothed, other.route, [end, other.end, ...(fromHere ? [start] : [])], fromHere ? 6 : 3)) {
        crossings++
        if (drawnAlikeSomewhere(other.segment, segment)) alikeCrossings++
        // The next attempts, a corridor or turn away, most likely cross it too: tested first, they reach a count certain
        // to lose sooner. Order changes nothing else, as an attempt is dropped only when no order could save it.
        if (index) others.unshift(...others.splice(index, 1))
      }
    }
    if (loses(crossings, alikeCrossings)) return undefined
    const score =
      alikeCrossings * 1e9 +
      hidden * 1e8 +
      crossings * 1e6 +
      close * 1e3 +
      Math.abs(value - across(start)) +
      Math.abs(value - across(end)) +
      Math.abs(jog - first) +
      Math.abs(turn - last)
    return {route: smoothed, score, close, hidden, value, crossings}
  }
  return {route, crowded, hides, onRuns}
}
