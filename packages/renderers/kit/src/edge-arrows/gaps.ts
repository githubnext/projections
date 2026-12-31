// Gap centring: a route running through the gap between two boundaries' outlines runs down the gap's middle (see
// `gap-lanes.ts` for routes that share a gap, and `gap-alignment.ts` for an S's run and an arrow's end).
import type {Point} from '../edge-arrows.js'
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
export const gapCenter = (gap: BoundaryGap): number => (gap.low + gap.high) / 2

/**
 * `gapCenter` under its earlier, UK spelling.
 *
 * @deprecated Use `gapCenter` (deprecations: renderer-uk-names).
 */
export const gapCentre = gapCenter

/** Where a gap's runs lie across: its centre line, moved by its lane in `lanes`. */
export const gapLine = (gap: BoundaryGap, lanes: ReadonlyMap<string, number>): number => gapCenter(gap) + (lanes.get(gap.id) ?? 0)

/**
 * Every gap between two boundaries (see `BoundaryGap`) with room for a route outside both gutters: facing sides more
 * than two `boundaryGutter`s apart, that face each other along some length, with no third boundary in between (a
 * boundary enclosing both is round the gap, not in it). Nested boundaries make no gap.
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
        const encloses = (outer: ArrowBoundary, inner: ArrowBoundary) =>
          outer.x <= inner.x &&
          outer.y <= inner.y &&
          outer.x + outer.width >= inner.x + inner.width &&
          outer.y + outer.height >= inner.y + inner.height
        const between = boundaries.some(
          other =>
            other !== first &&
            other !== second &&
            !(encloses(other, first) && encloses(other, second)) &&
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
  /** The axis across the gap (`BoundaryGap.across`): the one the run keeps constant. */
  across: 'x' | 'y'
  /** Where the run lies across the gap. */
  at: number
  /** Where it starts along the gap, clipped to where the gap is… */
  from: number
  /** …and where it ends. */
  to: number
  /** Its ends and the legs it joins there, so runs sharing the gap take lanes that cross each other's legs least. */
  ends: [GapRunEnd, GapRunEnd]
  /** A straight shaft between aligned ports, which keeps its line: `gapLanes` places other runs clear of it. */
  fixed?: boolean
}

/**
 * Grid lines along gaps (across `axis`, for gaps a run through keeps `axis`'s other coordinate): the ends of gaps
 * and midway between consecutive ones, so a course passing from one gap into another with a different centre line
 * has somewhere between them, or where they meet, to step from one line to the next.
 */
export function gapSeamLines(gaps: readonly BoundaryGap[], axis: 'x' | 'y'): number[] {
  const ends = [...new Set(gaps.flatMap(gap => (gap.across === axis ? [] : [gap.from, gap.to])))].toSorted((a, b) => a - b)
  return [...ends, ...ends.slice(1).map((end, index) => ((ends[index] ?? end) + end) / 2)]
}

/** Which side across a difference lies on, within `gapTolerance` of none. */
export function sideOf(difference: number): -1 | 0 | 1 {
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
      return [{gap: gap.id, across: gap.across, ...run, ends: [end(a, course[index - 1]), end(b, course[index + 2])]}]
    })
  })
}

/**
 * The gap centring rule, for a straight leg from `a` to `b` on the routing grid: 0 where it lies outside every gap
 * or on its gap's centre line (moved by its lane in `lanes`, by gap id, when routes share the gap), and Infinity
 * where it runs through a gap off that line. The legs an arrow's ports fix (leaving its source, arriving at its
 * target) are the renderer's: where one lies in a gap off its line no centred course exists, and the arrow keeps to
 * the boundaries uncentred, so an arrow between ports in line keeps its straight shaft. Centring that is the
 * renderer's, by aligning its ports (see `gapAlignedPort`).
 */
export function gapLegCost(a: Point, b: Point, gaps: readonly BoundaryGap[], lanes: ReadonlyMap<string, number>): number {
  for (const gap of gaps) {
    const run = inGap(a, b, gap)
    if (run && Math.abs(run.at - gapLine(gap, lanes)) > gapTolerance) return Infinity
  }
  return 0
}
