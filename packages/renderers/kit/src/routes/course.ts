// A route's course read back from its segments: the corners of the orthogonal course a square route rounds, and
// whether one drawing draws another (for `squareRoute`).
import type {Point} from '../edge-arrows.js'
import {sampleSpline, type Spline} from '../splines.js'
import {cleanPolyline} from './orthogonal.js'
import {
  cornerCell,
  cornerFidelity,
  cubicPoints,
  drawsWindow,
  layoutEpsilon,
  morphSampleSpacing,
  positionTolerance,
  segmentPoints,
  squareSlope,
} from '../constants.js'

export const unit = (from: Point, to: Point): Point | undefined => {
  const length = Math.hypot(to.x - from.x, to.y - from.y)
  return length > layoutEpsilon ? {x: (to.x - from.x) / length, y: (to.y - from.y) / length} : undefined
}

/** A direction's axis: `x` across the page, `y` along it, undefined when it slants. */
export const axisOf = (direction: Point): 'x' | 'y' | undefined => {
  if (Math.abs(direction.y) <= squareSlope) return 'x'
  return Math.abs(direction.x) <= squareSlope ? 'y' : undefined
}

/** A segment's heading where it starts and where it ends: from the first handle that leaves its end, and into the last. */
export function headings([p0, c1, c2, p3]: readonly Point[]): {start?: Point; end?: Point} {
  if (!p0 || !c1 || !c2 || !p3) return {}
  const start = unit(p0, c1) ?? unit(p0, c2) ?? unit(p0, p3)
  const end = unit(c2, p3) ?? unit(c1, p3) ?? unit(p0, p3)
  return {...(start ? {start} : {}), ...(end ? {end} : {})}
}

export const segmentsOf = (route: Spline): Point[][] => {
  const segments: Point[][] = []
  for (let index = 0; index + segmentPoints < route.length; index += segmentPoints) segments.push(route.slice(index, index + cubicPoints))
  return segments
}

/**
 * The corners a stretch between two square joins rounds, from the headings it leaves and arrives on: one where it turns
 * a quarter (where its runs would meet), two where it jogs (an S that ends heading as it began, its crossing halfway
 * along), none where it runs straight on. Undefined for a stretch that leaves or arrives slanted, or turns back.
 */
function stretchCorners(start: Point, end: Point, leaving: Point, arriving: Point): Point[] | undefined {
  const [from, to] = [axisOf(leaving), axisOf(arriving)]
  if (!from || !to) return undefined
  if (from !== to) return from === 'y' ? [{x: start.x, y: end.y}] : [{x: end.x, y: start.y}]
  if (leaving.x * arriving.x + leaving.y * arriving.y < 0) return undefined
  const across = from === 'y' ? Math.abs(end.x - start.x) : Math.abs(end.y - start.y)
  if (across <= positionTolerance) return []
  if (from === 'y') {
    const middle = (start.y + end.y) / 2
    return [
      {x: start.x, y: middle},
      {x: end.x, y: middle},
    ]
  }
  const middle = (start.x + end.x) / 2
  return [
    {x: middle, y: start.y},
    {x: middle, y: end.y},
  ]
}

/**
 * The orthogonal course a route rounds, read from its segments: it is cut at every join where it heads straight across
 * or along the page, and each stretch between such joins gives the corners it rounds (`stretchCorners`). Undefined when
 * it leaves or reaches a card slanted, or a stretch doesn't read as a turn or a jog.
 */
export function courseOf(route: Spline): Point[] | undefined {
  const segments = segmentsOf(route)
  const [first, last] = [route[0], route.at(-1)]
  if (!first || !last || !segments.length) return undefined
  const corners: Point[] = [first]
  let stretchStart = first
  let leaving: Point | undefined
  for (const [index, segment] of segments.entries()) {
    const {start, end} = headings(segment)
    if (!start || !end) continue
    leaving ??= start
    const next = segments[index + 1]
    const onward = next ? headings(next).start : undefined
    // A join where the route heads straight across or along, the same either side of it, ends a stretch.
    const square = axisOf(end) !== undefined && (!onward || Math.hypot(onward.x - end.x, onward.y - end.y) <= squareSlope)
    if (!square) continue
    const stretchEnd = segment[segmentPoints]
    if (!stretchEnd) return undefined
    const found = stretchCorners(stretchStart, stretchEnd, leaving, end)
    if (!found) return undefined
    corners.push(...found)
    stretchStart = stretchEnd
    leaving = undefined
  }
  if (leaving) return undefined
  corners.push(last)
  return cleanPolyline(corners)
}

const distance = (point: Point, [p, q]: readonly [Point, Point]) => {
  const [dx, dy] = [q.x - p.x, q.y - p.y]
  const length = dx * dx + dy * dy
  const t = length ? Math.max(0, Math.min(1, ((point.x - p.x) * dx + (point.y - p.y) * dy) / length)) : 0
  return Math.hypot(point.x - (p.x + dx * t), point.y - (p.y + dy * t))
}

/**
 * Whether every point of `points` lies within `cornerFidelity` of `course`, indexing the course's stretches by the
 * cells their ends fall in: a point within reach of a stretch is in one of those cells or a neighbour, since stretches
 * (at most `morphSampleSpacing`) are shorter than a cell.
 */
function withinCells(course: readonly Point[], points: readonly Point[]): boolean {
  const cells = new Map<string, [Point, Point][]>()
  const keyOf = (x: number, y: number) => `${Math.floor(x / cornerCell)},${Math.floor(y / cornerCell)}`
  for (const [index, p] of course.entries()) {
    const q = course[index + 1]
    if (!q) break
    for (const key of new Set([keyOf(p.x, p.y), keyOf(q.x, q.y)])) cells.set(key, [...(cells.get(key) ?? []), [p, q]])
  }
  const near = (point: Point) => {
    const [column, row] = [Math.floor(point.x / cornerCell), Math.floor(point.y / cornerCell)]
    return [-1, 0, 1].flatMap(dx => [-1, 0, 1].flatMap(dy => cells.get(`${column + dx},${row + dy}`) ?? []))
  }
  return points.every(point => near(point).some(stretch => distance(point, stretch) <= cornerFidelity))
}

/**
 * Whether a spline draws, to within `cornerFidelity`, every point of another: so drawing one for the other never jumps.
 * Both are read in order, so each point of the route is looked for near where the last was found along the drawing
 * (`drawsWindow`); a point a little out of reach there is looked for anywhere along it (`withinCells`), and one far out
 * of reach means it doesn't.
 */
export function draws(drawn: Spline, route: Spline): boolean {
  const course = sampleSpline(drawn, morphSampleSpacing)
  const points = sampleSpline(route, morphSampleSpacing)
  let at = 0
  let unsure = false
  for (const point of points) {
    let [best, found] = [Infinity, at]
    const last = Math.min(course.length - 1, at + drawsWindow.ahead)
    for (let index = Math.max(0, at - drawsWindow.back); index < last; index++) {
      const [p, q] = [course[index], course[index + 1]]
      const gap = p && q ? distance(point, [p, q]) : Infinity
      if (gap < best) [best, found] = [gap, index]
    }
    if (best > cornerFidelity * drawsWindow.far) return false
    unsure ||= best > cornerFidelity
    at = found
  }
  return !unsure || withinCells(course, points)
}
