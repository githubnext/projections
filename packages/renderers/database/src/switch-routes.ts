// A link's drawing while a scope switch moves its cards: carried along with its ends, or morphed between its two
// layouts' drawings, every run it draws square kept square.
import type {FrameLink} from './frame.js'
import type {LinkShape} from './links.js'
import {linkMorph, morphAt} from './link-morph.js'
import type {SchemaLayoutMode, SchemaPoint} from './schema.js'
import {alignedTolerance} from './constants.js'

/**
 * Each value's shift, where values in one run (consecutive and equal, as the ys along a horizontal run) share one: an
 * end's when the run reaches that end, else the mean of their own.
 */
function runShifts(values: readonly number[], shifts: readonly number[]): number[] {
  const shared = [...shifts]
  const last = values.length - 1
  const mean = (run: readonly number[]) => run.reduce((sum, value) => sum + value, 0) / run.length
  for (let first = 0; first <= last;) {
    const value = values[first] ?? 0
    let end = first
    while (end < last && Math.abs((values[end + 1] ?? value) - value) < alignedTolerance) end++
    if (end > first) {
      let shift = mean(shifts.slice(first, end + 1))
      if (first === 0) shift = shifts[0] ?? shift
      else if (end === last) shift = shifts[last] ?? shift
      shared.fill(shift, first, end + 1)
    }
    first = end + 1
  }
  return shared
}

/**
 * A route's waypoints carried along with its ends, now at `start` and `end`. Each waypoint moves by its ends' shifts,
 * weighted by how near it is to each, except along a straight run: the waypoints of a horizontal run share one shift
 * up or down, and those of a vertical run one shift sideways (the end's, where the run reaches an end), so a run drawn
 * horizontal or vertical stays so while the cards move.
 */
export function carriedRoute(points: readonly SchemaPoint[], start: SchemaPoint, end: SchemaPoint): SchemaPoint[] {
  const [first = start, last = end] = [points[0], points.at(-1)]
  const share = (index: number) => index / (points.length - 1)
  const weighted = (axis: 'x' | 'y') =>
    points.map((_, index) => (start[axis] - first[axis]) * (1 - share(index)) + (end[axis] - last[axis]) * share(index))
  const across = runShifts(
    points.map(point => point.y),
    weighted('y'),
  )
  const along = runShifts(
    points.map(point => point.x),
    weighted('x'),
  )
  const interior = points
    .slice(1, -1)
    .map((point, index) => ({x: point.x + (along[index + 1] ?? 0), y: point.y + (across[index + 1] ?? 0)}))
  return [start, ...interior, end]
}

/** A frame link's drawing as a stage's link shape (see `linkMorph`). */
const shapeOf = (link: FrameLink, mode: SchemaLayoutMode): LinkShape => ({
  mode,
  sides: link.sides,
  route: link.points.slice(1, -1),
  tracks: link.tracks,
  ports: {from: 0, to: 0},
  start: link.points[0] ?? {x: 0, y: 0},
  end: link.points.at(-1) ?? {x: 0, y: 0},
  signature: '',
})

/**
 * A link between ranks that crosses other ranks in the two layouts, `mix` of the way from `was` (in `modes[0]`) to
 * `link` (in `modes[1]`), its ends now at `start` and `end`: as the comparison morphs it (`linkMorph`), a crossing
 * both have moving with the cards, one only one has growing out of the end it is nearer. Undefined when the two can't
 * be morphed: another shape, layout or side.
 */
export function morphedRoute(
  was: FrameLink,
  link: FrameLink,
  modes: readonly [SchemaLayoutMode, SchemaLayoutMode],
  mix: number,
  start: SchemaPoint,
  end: SchemaPoint,
): {points: SchemaPoint[]; tracks: number[]} | undefined {
  if (was.shape !== 'curved' || link.shape !== 'curved') return undefined
  const morph = linkMorph(shapeOf(was, modes[0]), shapeOf(link, modes[1]))
  if (!morph) return undefined
  const {route, tracks} = morphAt(morph, mix, start, end)
  return {points: [start, ...route, end], tracks}
}
