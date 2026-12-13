// How the held union's routes run along one another: each route's course read once, by cell.
import type {Point} from '../edge-arrows.js'
import type {GraphLayout} from '../layout.js'
import {interpolateSpline, sampleSpline, type Spline} from '../splines.js'
import {heldLineApart, heldLineRun, heldTraceSpacing, heldTravelMixes} from '../constants.js'

/** A course's extent: its least and greatest coordinates on each axis. */
export interface Extent {
  left: number
  right: number
  top: number
  bottom: number
}

export function extentOf(points: readonly Point[]): Extent {
  const extent = {left: Infinity, right: -Infinity, top: Infinity, bottom: -Infinity}
  for (const {x, y} of points) {
    extent.left = Math.min(extent.left, x)
    extent.right = Math.max(extent.right, x)
    extent.top = Math.min(extent.top, y)
    extent.bottom = Math.max(extent.bottom, y)
  }
  return extent
}

/** The cell a point is in, `heldLineApart` square. */
const cellOf = (x: number, y: number) => `${Math.floor(x / heldLineApart)},${Math.floor(y / heldLineApart)}`

/**
 * A route's points every `heldTraceSpacing`, the cell each is in (`heldLineApart` square) and their extent, read once per
 * route: every attempt's check reads them again.
 */
const traced = new WeakMap<Spline, {points: Point[]; cells: string[]; extent: Extent}>()
function trace(route: Spline): {points: Point[]; cells: string[]; extent: Extent} {
  const known = traced.get(route)
  if (known) return known
  const points = sampleSpline(route, heldTraceSpacing)
  const found = {points, cells: points.map(point => cellOf(point.x, point.y)), extent: extentOf(points)}
  traced.set(route, found)
  return found
}

/** Routes' points by cell (`heldLineApart` square), then by look, so a route drawn alike is passed over whole. */
type LineGrid = Map<string, Map<string, {key: string; point: Point}[]>>

/** Adds a route's points (`trace`) to a grid, those in `cells` alone when given. */
function plot(grid: LineGrid, key: string, look: string, route: Spline, cells?: ReadonlySet<string>): void {
  const {points, cells: at} = trace(route)
  for (const [index, point] of points.entries()) {
    const cell = at[index] ?? ''
    if (cells && !cells.has(cell)) continue
    const byLook = grid.get(cell) ?? new Map<string, {key: string; point: Point}[]>()
    grid.set(cell, byLook)
    const bucket = byLook.get(look)
    if (bucket) bucket.push({key, point})
    else byLook.set(look, [{key, point}])
  }
}

/**
 * Each of the routes among `keys` that runs along a route drawn differently among `routes` (by key; `looks`, each
 * route's look by its key) for more than `heldLineRun`, as each other route's own run, with the routes it runs along:
 * whichever is painted last would hide the other, as the union's own routes, laid out on tracks apart, never do. Routes
 * drawn alike may share a course (a trunk), and routes that only meet or cross run along one another briefly. Only the
 * routes that reach near one of `keys` (and are in `among`, when given) are looked at, point by point.
 */
export function linesAlong(
  routes: ReadonlyMap<string, Spline>,
  keys: Iterable<string>,
  looks: ReadonlyMap<string, string>,
  among?: ReadonlySet<string>,
): Map<string, Set<string>> {
  const found = new Map<string, Set<string>>()
  const kept = [...keys].flatMap(key => {
    const route = routes.get(key)
    if (!route) return []
    const {points} = trace(route)
    return points.length ? [{key, points}] : []
  })
  if (!kept.length) return found
  // The cells the kept routes pass through and those beside them: only other routes' points there can be along them.
  const reach = new Set<string>()
  for (const {points} of kept) {
    for (const point of points) {
      const [cx, cy] = [Math.floor(point.x / heldLineApart), Math.floor(point.y / heldLineApart)]
      for (let dx = -1; dx <= 1; dx++) for (let dy = -1; dy <= 1; dy++) reach.add(`${cx + dx},${cy + dy}`)
    }
  }
  const grid: LineGrid = new Map()
  for (const [key, route] of routes) if (!among || among.has(key)) plot(grid, key, looks.get(key) ?? '', route, reach)
  // The routes drawn otherwise than `key` (`look`) that a point lies along.
  const along = (key: string, look: string, point: Point) => {
    const near = new Set<string>()
    const [cx, cy] = [Math.floor(point.x / heldLineApart), Math.floor(point.y / heldLineApart)]
    for (let dx = -1; dx <= 1; dx++) {
      for (let dy = -1; dy <= 1; dy++) {
        for (const [otherLook, bucket] of grid.get(`${cx + dx},${cy + dy}`) ?? []) {
          if (otherLook === look) continue
          for (const other of bucket) {
            if (other.key !== key && Math.hypot(other.point.x - point.x, other.point.y - point.y) < heldLineApart) near.add(other.key)
          }
        }
      }
    }
    return near
  }
  for (const {key, points} of kept) {
    // How far this route has run along each other route, up to this point, in its points (`heldTraceSpacing` apart).
    let runs = new Map<string, number>()
    for (const point of points) {
      const next = new Map<string, number>()
      for (const other of along(key, looks.get(key) ?? '', point)) next.set(other, (runs.get(other) ?? 0) + 1)
      runs = next
      for (const [other, run] of runs) {
        if (run * heldTraceSpacing > heldLineRun) found.set(key, (found.get(key) ?? new Set<string>()).add(other))
      }
    }
  }
  return found
}

/**
 * The routes among `keys` that run along a route drawn differently (see `linesAlong`), other than one `allowed` lets it
 * (the routes each may run along, by key).
 */
export function routesAlong(
  routes: ReadonlyMap<string, Spline>,
  keys: Iterable<string>,
  looks: ReadonlyMap<string, string>,
  among?: ReadonlySet<string>,
  allowed?: ReadonlyMap<string, ReadonlySet<string>>,
): Set<string> {
  const found = new Set<string>()
  for (const [key, others] of linesAlong(routes, keys, looks, among)) {
    if ([...others].some(other => !allowed?.get(key)?.has(other))) found.add(key)
  }
  return found
}

/** Whether two extents come within `margin` of each other. */
const meet = (a: Extent, b: Extent, margin: number) =>
  a.left <= b.right + margin && b.left <= a.right + margin && a.top <= b.bottom + margin && b.top <= a.bottom + margin

/** A held route, by its course and how it is drawn (see `linesTravel`). */
export interface NearLine {
  route: Spline
  look: string
}

/**
 * How far the routes `from` and `to` both draw, that come within `heldLineApart` of one of `near` drawn differently
 * (`looks`, each route's look by its key) somewhere between them, travel from one to the other as a morph moves them:
 * the most any control point moves once the two are split alike (`interpolateSpline`, linear in the mix). Routes in
 * `unmorphed` are passed over (one redrawn keeps one layout's course, faded out mid-move; one not drawn then doesn't
 * matter), and a route either draws alone moves with its cards.
 */
export function linesTravel(
  from: GraphLayout,
  to: GraphLayout,
  near: readonly NearLine[],
  looks: ReadonlyMap<string, string>,
  unmorphed: ReadonlySet<string> = new Set(),
): number {
  const extents = near.map(line => ({look: line.look, extent: extentOf(line.route)}))
  let furthest = 0
  for (const [key, a] of from.routes) {
    const b = to.routes.get(key)
    if (!b || a === b || unmorphed.has(key)) continue
    const swept = extentOf([...a, ...b]),
      look = looks.get(key) ?? ''
    if (!extents.some(other => other.look !== look && meet(swept, other.extent, heldLineApart))) continue
    // Read inside the morph (at its ends it returns the routes as they are, not split alike): linear in the mix.
    const [first, second] = heldTravelMixes
    const [early, late] = [interpolateSpline(a, b, first), interpolateSpline(a, b, second)]
    for (const [index, point] of early.entries()) {
      const other = late[index] ?? point
      furthest = Math.max(furthest, Math.hypot(other.x - point.x, other.y - point.y) / (second - first))
    }
  }
  return furthest
}
