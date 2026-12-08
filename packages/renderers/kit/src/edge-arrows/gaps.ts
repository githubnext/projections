// Gap centring: a route running through the gap between two boundaries' outlines runs down the gap's middle, and
// routes that share a gap are spread evenly about it.
import type {Point} from '../edge-arrows.js'
import {sTurn, type RouteOptions} from '../routes/s-bend.js'
import {trackSpacing} from '../routes/tracks.js'
import type {ArrowBoundary} from './boundaries.js'
import {boundaryGutter, gapTolerance} from './constants.js'

/**
 * The gap between two boundaries' facing sides, where nothing else lies between them: one boundary's right side and
 * another's left (`across` is `x`: a run through it is vertical), or one's bottom and another's top (`across` is `y`).
 */
export interface BoundaryGap {
  /** Which gap this is: the axis across it and the indices of the two boundaries, in the order they come along it. */
  id: string
  /** The axis across the gap: the one a run through it keeps constant. */
  across: 'x' | 'y'
  /** The nearer side, across: the first boundary's far side. */
  low: number
  /** The farther side, across: the second boundary's near side. */
  high: number
  /** Where along the gap both boundaries face each other: from here… */
  from: number
  /** …to here. */
  to: number
}

/** The gap's centre line, across: halfway between its sides. */
export const gapCentre = (gap: BoundaryGap): number => (gap.low + gap.high) / 2

/** Where a gap's runs lie across: its centre line, moved by its lane in `lanes`. */
export const gapLine = (gap: BoundaryGap, lanes: ReadonlyMap<string, number>): number => gapCentre(gap) + (lanes.get(gap.id) ?? 0)

/**
 * Every gap between two boundaries (see `BoundaryGap`) with room for a route outside both gutters: facing sides more
 * than two `boundaryGutter`s apart, that face each other along some length, with no third boundary in between. Nested
 * boundaries make no gap.
 */
export function boundaryGaps(boundaries: readonly ArrowBoundary[]): BoundaryGap[] {
  const gaps: BoundaryGap[] = []
  for (const across of ['x', 'y'] as const) {
    const along = across === 'x' ? 'y' : 'x'
    const size = across === 'x' ? 'width' : 'height'
    const length = across === 'x' ? 'height' : 'width'
    boundaries.forEach((first, i) => {
      boundaries.forEach((second, j) => {
        const low = first[across] + first[size],
          high = second[across]
        const from = Math.max(first[along], second[along]),
          to = Math.min(first[along] + first[length], second[along] + second[length])
        if (high - low <= 2 * boundaryGutter || to <= from) return
        const between = boundaries.some(
          other =>
            other !== first &&
            other !== second &&
            other[across] < high &&
            other[across] + other[size] > low &&
            other[along] < to &&
            other[along] + other[length] > from,
        )
        if (!between) gaps.push({id: `${across}:${i}:${j}`, across, low, high, from, to})
      })
    })
  }
  return gaps
}

/** One end of a run through a gap: where along the gap it is, and which side across the route goes on from there. */
export interface GapRunEnd {
  /** Where along the gap the run ends (its whole run, not clipped to the gap). */
  along: number
  /** Which way across the route's leg from there goes: -1 toward the gap's low side, 1 its high side, 0 none. */
  side: -1 | 0 | 1
}

/** Where a route runs in a gap: its position across, its extent along inside the gap, and its two ends. */
export interface GapRun {
  /** The gap's `BoundaryGap.id`. */
  gap: string
  /** Where the run lies across the gap. */
  at: number
  /** Where it starts along the gap, clipped to where the gap is… */
  from: number
  /** …and where it ends. */
  to: number
  /** Its ends and the legs it joins there, so runs sharing the gap take lanes that cross each other's legs least. */
  ends: [GapRunEnd, GapRunEnd]
}

/** Which side across a difference lies on, within `gapTolerance` of none. */
function sideOf(difference: number): -1 | 0 | 1 {
  if (Math.abs(difference) <= gapTolerance) return 0
  return difference < 0 ? -1 : 1
}

/** Whether a straight run from `a` to `b` lies inside `gap`: parallel to it, between its sides and along it. */
export function inGap(a: Point, b: Point, gap: BoundaryGap): {at: number; from: number; to: number} | undefined {
  const along = gap.across === 'x' ? 'y' : 'x'
  if (a[gap.across] !== b[gap.across] && Math.abs(a[gap.across] - b[gap.across]) > gapTolerance) return undefined
  const at = a[gap.across]
  if (at <= gap.low || at >= gap.high) return undefined
  const from = Math.max(gap.from, Math.min(a[along], b[along])),
    to = Math.min(gap.to, Math.max(a[along], b[along]))
  return to > from ? {at, from, to} : undefined
}

/**
 * Where a course of straight runs (a polyline) runs through `gaps`: one `GapRun` for each run that lies inside one
 * (see `BoundaryGap`), for `gapLanes`.
 */
export function gapRuns(points: readonly Point[], gaps: readonly BoundaryGap[]): GapRun[] {
  // Its runs whole: a point on the line through its neighbours (a grid line it passes) is no corner.
  const course = points.filter((point, index) => {
    const before = points[index - 1],
      after = points[index + 1]
    if (!before || !after) return true
    const straight = (axis: 'x' | 'y') =>
      Math.abs(before[axis] - point[axis]) <= gapTolerance && Math.abs(after[axis] - point[axis]) <= gapTolerance
    return !straight('x') && !straight('y')
  })
  return course.flatMap((a, index) => {
    const b = course[index + 1]
    if (!b) return []
    return gaps.flatMap(gap => {
      const run = inGap(a, b, gap)
      if (!run) return []
      const along = gap.across === 'x' ? 'y' : 'x'
      const end = (at: Point, next: Point | undefined): GapRunEnd => ({
        along: at[along],
        side: next ? sideOf(next[gap.across] - run.at) : 0,
      })
      return [{gap: gap.id, ...run, ends: [end(a, course[index - 1]), end(b, course[index + 2])]}]
    })
  })
}

/**
 * The gap centring rule, for a straight leg from `a` to `b` on the routing grid: 0 where it lies outside every gap
 * or on its gap's centre line (moved by its lane in `lanes`, by gap id, when routes share the gap), and Infinity
 * where it runs through a gap off that line.
 */
export function gapLegCost(a: Point, b: Point, gaps: readonly BoundaryGap[], lanes: ReadonlyMap<string, number>): number {
  for (const gap of gaps) {
    const run = inGap(a, b, gap)
    if (run && Math.abs(run.at - gapLine(gap, lanes)) > gapTolerance) return Infinity
  }
  return 0
}

/**
 * How many times two runs' legs cross, with `low` in the lane nearer the gap's low side: a leg leaving a run toward
 * the other run's side crosses it where it leaves within the other's extent along the gap.
 */
function crossings(low: GapRun, high: GapRun): number {
  const within = (end: GapRunEnd, run: GapRun) =>
    end.along > Math.min(run.ends[0].along, run.ends[1].along) && end.along < Math.max(run.ends[0].along, run.ends[1].along)
  return (
    low.ends.filter(end => end.side === 1 && within(end, high)).length + high.ends.filter(end => end.side === -1 && within(end, low)).length
  )
}

/**
 * Lanes (`BoxEdgeOptions.gapLanes`) for routes drawn together, so no two runs through one gap lie on one another:
 * runs that overlap along a gap are spread evenly about its centre line, `spacing` apart, or closer where the gap
 * between its gutters is narrower than that, in the order across in which their legs in and out cross each other's
 * runs least (each placed where it adds fewest crossings; earlier routes first where it's even). One map per route
 * (`BoxEdge.gaps` of each), from gap id to the lane's offset from the centre line; a run that shares its gap with
 * none keeps the centre line.
 */
export function gapLanes(
  routes: readonly (readonly GapRun[] | undefined)[],
  gaps: readonly BoundaryGap[],
  spacing = trackSpacing,
): Map<string, number>[] {
  const lanes = routes.map(() => new Map<string, number>())
  for (const gap of gaps) {
    const runs = routes.flatMap((route, index) => (route ?? []).filter(run => run.gap === gap.id).map(run => ({run, index})))
    // Runs that overlap along the gap, chained: each such group is spread across the gap together.
    const groups: (typeof runs)[] = []
    for (const item of runs.toSorted((p, q) => p.run.from - q.run.from)) {
      const group = groups.at(-1)
      if (group && Math.max(...group.map(other => other.run.to)) > item.run.from) group.push(item)
      else groups.push([item])
    }
    const room = gap.high - gap.low - 2 * boundaryGutter
    for (const group of groups) {
      // Each route once, by its first run in the group.
      const members = [...new Map(group.toReversed().map(item => [item.index, item.run])).entries()].toSorted(([p], [q]) => p - q)
      if (members.length < 2) continue
      const order: (typeof members)[number][] = []
      for (const member of members) {
        const cost = (position: number) =>
          order.reduce((sum, other, at) => sum + (at < position ? crossings(other[1], member[1]) : crossings(member[1], other[1])), 0)
        let best = order.length
        for (let position = order.length - 1; position >= 0; position--) if (cost(position) < cost(best)) best = position
        order.splice(best, 0, member)
      }
      const step = Math.min(spacing, room / (order.length - 1))
      for (const [position, [index]] of order.entries()) lanes[index]?.set(gap.id, (position - (order.length - 1) / 2) * step)
    }
  }
  return lanes
}

/**
 * Gap centring for an S (see `sBend`) from `start` to `end` along `axis`: the options that put its crossing run on
 * the centre line (or lane, in `lanes`) of the gap it crosses between its ends' boundaries, and that run; undefined
 * where no gap lies between its ends, or the S can't turn there. Of several gaps, the one nearest its run.
 */
export function centredS(
  start: Point,
  end: Point,
  axis: Point,
  options: RouteOptions,
  {gaps, lanes}: {gaps: readonly BoundaryGap[]; lanes: ReadonlyMap<string, number>},
): {options: RouteOptions; run: GapRun} | undefined {
  const turn = sTurn(start, end, axis, options)
  if (!turn) return undefined
  const across = axis.x === 0 ? 'y' : 'x'
  const along = across === 'x' ? 'y' : 'x'
  const sign = axis[across]
  const runFrom = Math.min(start[along], end[along]),
    runTo = Math.max(start[along], end[along])
  const now = start[across] + sign * turn.middle
  const candidates = gaps.flatMap(gap => {
    const line = gapLine(gap, lanes)
    const from = Math.max(gap.from, runFrom),
      to = Math.min(gap.to, runTo)
    if (gap.across !== across || (line - start[across]) * sign <= 0 || (end[across] - line) * sign <= 0 || to <= from) return []
    return [{gap, line, from, to}]
  })
  const nearest = candidates.toSorted((p, q) => Math.abs(p.line - now) - Math.abs(q.line - now))[0]
  if (!nearest) return undefined
  const centred = {...options, track: (options.track ?? 0) + (nearest.line - now) * sign}
  // Kept only where the S can turn there: its band may hold its middle elsewhere.
  const moved = sTurn(start, end, axis, centred)
  if (!moved || Math.abs(start[across] + sign * moved.middle - nearest.line) > gapTolerance) return undefined
  const run: GapRun = {
    gap: nearest.gap.id,
    at: nearest.line,
    from: nearest.from,
    to: nearest.to,
    ends: [
      {along: start[along], side: sideOf(start[across] - nearest.line)},
      {along: end[along], side: sideOf(end[across] - nearest.line)},
    ],
  }
  return {options: centred, run}
}
