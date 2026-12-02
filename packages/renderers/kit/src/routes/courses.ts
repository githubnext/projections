// Where two routes run on one course: one drawn over the other hides it there.
import type {Point} from '../edge-arrows.js'
import {sampleSpline, type Spline} from '../splines.js'

/** How near, in layout units, two strokes run to read as one line: within a stroke's width of each other. */
const touching = 2
/** How far apart, in layout units, a course is sampled. */
const spacing = 2
/** How far, in layout units, two routes may run so before one hides the other: a crossing or a meeting is shorter. */
export const hidingLength = 12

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
const cellKey = (column: number, row: number) => (column + 0x100000) * 0x200000 + (row + 0x100000)
const cellOf = (x: number, y: number) => cellKey(Math.floor(x / touching), Math.floor(y / touching))

interface Entry<K> {
  key: K
  x: number
  y: number
}

/** An empty `CourseIndex` of routes drawn as `drawing` says: only routes drawn differently can hide one another. */
export function courseIndex<K>(drawing: (key: K) => string): CourseIndex<K> {
  // Each cell's samples by drawing, so a route's own drawing (a trunk of routes drawn alike) costs nothing to pass over.
  const cells = new Map<number, Map<string, Entry<K>[]>>()
  const courses = new Map<K, {cells: number[]; points: Point[]; box: readonly [number, number, number, number]; group: string}>()
  const remove = (key: K) => {
    const known = courses.get(key)
    if (!known) return
    const group = drawing(key)
    for (const cell of new Set(known.cells)) {
      const groups = cells.get(cell)
      if (!groups) continue
      const list = (groups.get(group) ?? []).filter(entry => entry.key !== key)
      if (list.length > 0) groups.set(group, list)
      else groups.delete(group)
      if (groups.size === 0) cells.delete(cell)
    }
    courses.delete(key)
  }
  const set = (key: K, route: Spline) => {
    remove(key)
    const points = route.length ? sampleSpline(route, spacing) : []
    const group = drawing(key)
    const keys: number[] = []
    for (const point of points) {
      const cell = cellOf(point.x, point.y)
      keys.push(cell)
      const groups = cells.get(cell) ?? new Map<string, Entry<K>[]>()
      cells.set(cell, groups)
      const entry = {key, x: point.x, y: point.y}
      const list = groups.get(group)
      if (list) list.push(entry)
      else groups.set(group, [entry])
    }
    let [left, right, top, bottom] = [Infinity, -Infinity, Infinity, -Infinity]
    for (const point of points) {
      left = Math.min(left, point.x)
      right = Math.max(right, point.x)
      top = Math.min(top, point.y)
      bottom = Math.max(bottom, point.y)
    }
    courses.set(key, {cells: keys, points, box: [left - touching, right + touching, top - touching, bottom + touching], group})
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
    const runs = new Map<K, number>()
    const hidden = new Set<K>()
    const group = drawing(key)
    const own = courses.get(key)
    if (!own) return []
    // Only routes drawn differently whose bounds meet this one's can run along it: most routes have none to look for.
    const [left, right, top, bottom] = own.box
    const reachable = [...courses].some(
      ([other, {box, group: drawn}]) =>
        drawn !== group && other !== key && box[0] <= right && box[1] >= left && box[2] <= bottom && box[3] >= top,
    )
    if (!reachable) return []
    const near = new Set<K>()
    for (const point of own.points) {
      near.clear()
      nearby(point, group, counted, near)
      for (const other of runs.keys()) if (!near.has(other)) runs.delete(other)
      for (const other of near) {
        const run = (runs.get(other) ?? 0) + spacing
        runs.set(other, run)
        if (run > hidingLength) hidden.add(other)
      }
    }
    return [...hidden]
  }
  return {set, along}
}
