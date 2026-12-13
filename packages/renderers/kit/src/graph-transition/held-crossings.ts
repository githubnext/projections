// Whether a transition holding a union with cards kept in place draws a relationship through a card, or along another.
import type {Point} from '../edge-arrows.js'
import type {GraphLayout} from '../layout.js'
import type {GraphFrame} from '../graph-transition.js'
import type {Ends} from './timing.js'
import {sampleSpline, type Spline} from '../splines.js'
import {
  heldCardInset,
  heldEaseSlope,
  heldLineApart,
  heldLineRun,
  heldSweepMost,
  heldSweepStep,
  heldTraceSpacing,
  heldUnionSamples,
  heldVisible,
} from '../constants.js'

/** A move between two stages, on the transition's progress (see `LayoutMove`). */
export interface MoveWindow {
  time: number
  radius: number
}

/** A box by its centre and size, layout units. */
type Box = Point & {width: number; height: number}

/** A course's extent: its least and greatest coordinates on each axis. */
interface Extent {
  left: number
  right: number
  top: number
  bottom: number
}

function extentOf(points: readonly Point[]): Extent {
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

/** Whether a box reaches into an extent grown by `margin`. */
const reaches = (box: Box, extent: Extent, margin = 0) =>
  box.x + box.width / 2 >= extent.left - margin &&
  box.x - box.width / 2 <= extent.right + margin &&
  box.y + box.height / 2 >= extent.top - margin &&
  box.y - box.height / 2 <= extent.bottom + margin

/** Whether a point is inside a box by more than `heldCardInset`: touching its border isn't. */
function inside(box: Box, point: Point): boolean {
  return (
    point.x > box.x - box.width / 2 + heldCardInset &&
    point.x < box.x + box.width / 2 - heldCardInset &&
    point.y > box.y - box.height / 2 + heldCardInset &&
    point.y < box.y + box.height / 2 - heldCardInset
  )
}

/**
 * The cards among `cards` a course (`points`) passes through, its own ends included (a route back to its source can bend
 * through it): its ends touch their cards' borders, which `inside` doesn't count. Only the cards that reach its extent
 * are looked at point by point.
 */
function passedThrough<T extends Box & {id: string}>(points: readonly Point[], cards: readonly T[]): T[] {
  if (!points.length) return []
  const extent = extentOf(points)
  return cards.filter(card => reaches(card, extent) && points.some(point => inside(card, point)))
}

/**
 * The progress values at which the held union's moves are read: across each move into or out of a stage that holds it
 * (`held`, by index into `stages`), both ends included, close enough together that no card moves further than
 * `heldSweepStep` from one to the next, however its move eases (`heldEaseSlope`), so none can pass a route unseen
 * between two; at least `heldUnionSamples` a move. Undefined when a move would need more than `heldSweepMost`: its cards
 * travel too far to read closely enough, so the union is not held. While it is held it stands still, which
 * `heldRoutesCross` checks whatever is visible when.
 */
export function heldSamples(stages: readonly GraphLayout[], moves: readonly MoveWindow[], held: GraphLayout): number[] | undefined {
  const samples: number[] = []
  for (const [index, move] of moves.entries()) {
    const [from, to] = [stages[index], stages[index + 1]]
    if (!from || !to || [from, to].filter(stage => stage === held).length !== 1) continue
    let furthest = 0
    for (const [id, point] of from.points) {
      const next = to.points.get(id)
      if (next) furthest = Math.max(furthest, Math.hypot(next.x - point.x, next.y - point.y))
    }
    const count = Math.max(heldUnionSamples, Math.ceil((furthest * heldEaseSlope) / heldSweepStep))
    if (count > heldSweepMost) return undefined
    const start = move.time - move.radius,
      end = move.time + move.radius
    for (let step = 0; step <= count; step++) samples.push(start + ((end - start) * step) / count)
  }
  return samples.map(value => Math.min(1, Math.max(0, value)))
}

/**
 * The cards `moved` whose relationships the held union (`held`) routes through a card, or through which it routes
 * one, whenever either is drawn: the union stands still while held, and which cards and relationships show changes
 * over the steps (an addition before a removal shows both), so every one is checked against every other. Boundaries
 * and the routes they draw (`ends` has no entry) are left out.
 */
export function heldRoutesCross(held: GraphLayout, moved: ReadonlySet<string>, ends: ReadonlyMap<string, Ends>): Set<string> {
  const involved = new Set<string>()
  const cards = [...held.points]
    .filter(([id]) => !held.groups.has(id))
    .flatMap(([id, point]) => {
      const size = held.sizes.get(id)
      return size ? [{id, ...point, ...size}] : []
    })
  const movedCards = cards.filter(card => moved.has(card.id))
  for (const [key, route] of held.routes) {
    const edge = ends.get(key)
    if (!edge) continue
    const own = [edge.from, edge.to].filter(id => moved.has(id))
    const against = own.length ? cards : movedCards
    if (!against.length) continue
    for (const card of passedThrough(sampleSpline(route), against)) {
      for (const id of moved.has(card.id) ? [...own, card.id] : own) involved.add(id)
    }
  }
  return involved
}

/**
 * The cards `moved` that a relationship drawn through a card involves at any of the progress values `samples` of
 * `frame`: a relationship from or to one of them through any card, or any relationship through one of them.
 */
export function heldCrossings(
  frame: (progress: number) => GraphFrame,
  moved: ReadonlySet<string>,
  samples: readonly number[],
): Set<string> {
  const involved = new Set<string>()
  for (const progress of samples) {
    const drawn = frame(progress)
    const cards = drawn.nodes.filter(node => !node.group && node.opacity > heldVisible)
    const movedCards = cards.filter(card => moved.has(card.id))
    for (const edge of drawn.edges) {
      if (edge.containment || edge.opacity <= heldVisible) continue
      const own = [edge.fromId, edge.toId].filter(id => moved.has(id))
      const against = own.length ? cards : movedCards
      if (!against.length) continue
      for (const card of passedThrough(sampleSpline(edge.points), against)) {
        for (const id of moved.has(card.id) ? [...own, card.id] : own) involved.add(id)
      }
    }
  }
  return involved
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
 * The cards `moved` whose routes, drawn again in the held union (`held`), run along a route drawn differently (`looks`,
 * each route's look by its key) for more than `heldLineRun`, as each other route's own run: whichever is painted last
 * would hide the other, as the union's own routes, laid out on tracks apart, never do. Routes drawn alike may share a
 * course (a trunk), and routes that only meet or cross run along one another briefly. Only the routes that reach near a
 * kept card's route are looked at, point by point.
 */
export function heldRoutesOverlap(
  held: GraphLayout,
  moved: ReadonlySet<string>,
  ends: ReadonlyMap<string, Ends>,
  looks: ReadonlyMap<string, string>,
): Set<string> {
  const involved = new Set<string>()
  const kept = [...held.routes].flatMap(([key, route]) => {
    const edge = ends.get(key)
    const own = edge ? [edge.from, edge.to].filter(id => moved.has(id)) : []
    if (!own.length) return []
    const {points, extent} = trace(route)
    return points.length ? [{key, own, points, extent}] : []
  })
  if (!kept.length) return involved
  // The cells the kept routes pass through and those beside them: only other routes' points there can be along them.
  const reach = new Set<string>()
  for (const {points} of kept) {
    for (const point of points) {
      const [cx, cy] = [Math.floor(point.x / heldLineApart), Math.floor(point.y / heldLineApart)]
      for (let dx = -1; dx <= 1; dx++) for (let dy = -1; dy <= 1; dy++) reach.add(`${cx + dx},${cy + dy}`)
    }
  }
  const grid: LineGrid = new Map()
  for (const [key, route] of held.routes) plot(grid, key, looks.get(key) ?? '', route, reach)
  // The routes drawn otherwise than `key` (`look`) that a point lies along.
  const along = (key: string, look: string, point: Point) => {
    const found = new Set<string>()
    const [cx, cy] = [Math.floor(point.x / heldLineApart), Math.floor(point.y / heldLineApart)]
    for (let dx = -1; dx <= 1; dx++) {
      for (let dy = -1; dy <= 1; dy++) {
        for (const [otherLook, bucket] of grid.get(`${cx + dx},${cy + dy}`) ?? []) {
          if (otherLook === look) continue
          for (const other of bucket) {
            if (other.key !== key && Math.hypot(other.point.x - point.x, other.point.y - point.y) < heldLineApart) found.add(other.key)
          }
        }
      }
    }
    return found
  }
  for (const {key, own, points} of kept) {
    // How far this route has run along each other route, up to this point, in its points (`heldTraceSpacing` apart).
    let runs = new Map<string, number>()
    for (const point of points) {
      const next = new Map<string, number>()
      for (const other of along(key, looks.get(key) ?? '', point)) next.set(other, (runs.get(other) ?? 0) + 1)
      runs = next
      if ([...runs.values()].some(run => run * heldTraceSpacing > heldLineRun)) {
        for (const id of own) involved.add(id)
        break
      }
    }
  }
  return involved
}
