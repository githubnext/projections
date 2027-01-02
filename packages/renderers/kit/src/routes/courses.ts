// Where two routes run on one course: one drawn over the other hides it there.
import type {Point} from '../edge-arrows.js'
import {pieceSampleCount, pieceSamples, type Spline} from '../splines.js'
import {cellKeyOffset, cellKeyStride, hidingLength, segmentPoints} from '../constants.js'
export {hidingLength} from '../constants.js'

/** How near, in layout units, two strokes run to read as one line: within a stroke's width of each other. */
const touching = 2
/** How far apart, in layout units, a course is sampled. */
const spacing = 2

/** Routes' courses by key, sampled into `touching`-sized cells, for finding where one runs along another drawn differently. */
export interface CourseIndex<K> {
  /** Adds a route, or replaces one under the same key (an empty route takes it out). */
  set: (key: K, route: Spline) => void
  /**
   * The routes drawn differently from `key` (another `drawing`) it runs along without a break for more than
   * `hidingLength`, of those `counted` keeps: where one would hide the other.
   */
  along: (key: K, counted?: (other: K) => boolean) => K[]
}

// Cells by number, not string: lookups are the index's inner loop. Layouts stay well within ±2^20 cells.
const cellKey = (column: number, row: number) => (column + cellKeyOffset) * cellKeyStride + (row + cellKeyOffset)
const cellOf = (x: number, y: number) => cellKey(Math.floor(x / touching), Math.floor(y / touching))

interface Entry<K> {
  key: K
  x: number
  y: number
}

/** Left, right, top and bottom. */
type Box = readonly [number, number, number, number]

const meets = (a: Box, b: Box) => a[0] <= b[1] && a[1] >= b[0] && a[2] <= b[3] && a[3] >= b[2]

/** The bounds of `points`, `touching` wider on every side. */
function widened(points: Iterable<Point>): Box {
  let [left, right, top, bottom] = [Infinity, -Infinity, Infinity, -Infinity]
  for (const point of points) {
    left = Math.min(left, point.x)
    right = Math.max(right, point.x)
    top = Math.min(top, point.y)
    bottom = Math.max(bottom, point.y)
  }
  return [left - touching, right + touching, top - touching, bottom + touching]
}

interface Course {
  route: Spline
  group: string
  /** Bounds of its control points (which hold the whole curve), `touching` wider on every side. */
  box: Box
  /** Each cubic segment's bounds likewise: a point of another route can come near only where one of these meets its own. */
  pieces: Box[]
  /** Each segment's samples (`pieceSamples`; the first also holds the route's start), once a route needs them. */
  samples: (Point[] | undefined)[]
  /** The cells its sampled segments' entries are in. */
  cells: Set<number>
}

/**
 * An empty `CourseIndex` of routes drawn as `drawing` says: only routes drawn differently can hide one another. A route
 * is sampled into cells segment by segment, and only where a route drawn differently comes near enough to need it: a
 * point can be within `touching` of another route only inside the bounds of one of that route's segments, so the long
 * stretches of a route that no other comes near are never sampled or looked up. The result is as if every route were
 * sampled whole.
 */
export function courseIndex<K>(drawing: (key: K) => string): CourseIndex<K> {
  // Each cell's samples by drawing, so a route's own drawing (a trunk of routes drawn alike) costs nothing to pass over.
  const cells = new Map<number, Map<string, Entry<K>[]>>()
  const courses = new Map<K, Course>()
  const remove = (key: K) => {
    const known = courses.get(key)
    if (!known) return
    for (const cell of known.cells) {
      const groups = cells.get(cell)
      if (!groups) continue
      const list = (groups.get(known.group) ?? []).filter(entry => entry.key !== key)
      if (list.length > 0) groups.set(known.group, list)
      else groups.delete(known.group)
      if (groups.size === 0) cells.delete(cell)
    }
    courses.delete(key)
  }
  /** How many samples segment `piece` has, without entering them into the cells. */
  const pieceCount = (course: Course, piece: number) =>
    course.samples[piece]?.length ?? pieceSampleCount(course.route, piece * segmentPoints, spacing) + (piece === 0 ? 1 : 0)
  /** Segment `piece`'s samples, entered into the cells the first time they are needed. */
  const sample = (key: K, course: Course, piece: number): Point[] => {
    const known = course.samples[piece]
    if (known) return known
    const points = pieceSamples(course.route, piece * segmentPoints, spacing)
    if (piece === 0) points.unshift(course.route[0]!)
    for (const point of points) {
      const cell = cellOf(point.x, point.y)
      course.cells.add(cell)
      const groups = cells.get(cell) ?? new Map<string, Entry<K>[]>()
      cells.set(cell, groups)
      const entry = {key, x: point.x, y: point.y}
      const list = groups.get(course.group)
      if (list) list.push(entry)
      else groups.set(course.group, [entry])
    }
    course.samples[piece] = points
    return points
  }
  const set = (key: K, route: Spline) => {
    remove(key)
    const pieces: Box[] = []
    for (let index = 0; index + segmentPoints < route.length; index += segmentPoints) {
      pieces.push(widened(route.slice(index, index + segmentPoints + 1)))
    }
    courses.set(key, {route, group: drawing(key), box: widened(route), pieces, samples: [], cells: new Set()})
  }
  const nearby = (point: Point, group: string, counted: ((other: K) => boolean) | undefined, found: Set<K>) => {
    const [column, row] = [Math.floor(point.x / touching), Math.floor(point.y / touching)]
    for (let x = column - 1; x <= column + 1; x++) {
      for (let y = row - 1; y <= row + 1; y++) {
        const groups = cells.get(cellKey(x, y))
        if (!groups) continue
        for (const [other, entries] of groups) {
          if (other === group) continue
          for (const entry of entries) {
            if (found.has(entry.key)) continue
            const [dx, dy] = [entry.x - point.x, entry.y - point.y]
            if (dx * dx + dy * dy < touching * touching && (!counted || counted(entry.key))) found.add(entry.key)
          }
        }
      }
    }
  }
  const along = (key: K, counted?: (other: K) => boolean) => {
    const own = courses.get(key)
    if (!own) return []
    // Its segments another route drawn differently can come near, the other route's segments that can come near it
    // sampled now, if they weren't.
    const near = own.pieces.map(() => false)
    for (const [other, course] of courses) {
      if (course.group === own.group || other === key || !meets(course.box, own.box)) continue
      course.pieces.forEach((box, piece) => {
        if (!meets(box, own.box)) return
        let reaches = false
        own.pieces.forEach((ownBox, ownPiece) => {
          if (!meets(box, ownBox)) return
          near[ownPiece] = true
          reaches = true
        })
        if (reaches) sample(other, course, piece)
      })
    }
    const runs = new Map<K, number>()
    // Each hidden route by the sample where its run first passed `hidingLength`.
    const hidden = new Map<K, number>()
    const found = new Set<K>()
    let at = 0
    near.forEach((reached, piece) => {
      // A segment no other route comes near breaks every run along it.
      if (!reached) {
        runs.clear()
        at += pieceCount(own, piece)
        return
      }
      for (const point of sample(key, own, piece)) {
        at++
        found.clear()
        nearby(point, own.group, counted, found)
        for (const other of runs.keys()) if (!found.has(other)) runs.delete(other)
        for (const other of found) {
          const run = (runs.get(other) ?? 0) + spacing
          runs.set(other, run)
          if (run > hidingLength && !hidden.has(other)) hidden.set(other, at)
        }
      }
    })
    if (hidden.size < 2) return [...hidden.keys()]
    // Ordered where each run passed `hidingLength`, then as the routes were added: never by the order they happened to be
    // sampled in, so the result doesn't depend on which routes were asked about before.
    const order = new Map([...courses.keys()].map((other, index) => [other, index]))
    return [...hidden.keys()].sort((a, b) => hidden.get(a)! - hidden.get(b)! || order.get(a)! - order.get(b)!)
  }
  return {set, along}
}
