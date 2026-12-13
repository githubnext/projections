// Whether a transition holding a union with cards kept in place draws a relationship through a card, or along another.
import type {Point} from '../edge-arrows.js'
import type {GraphLayout} from '../layout.js'
import type {GraphFrame} from '../graph-transition.js'
import type {Ends} from './timing.js'
import {sampleSpline} from '../splines.js'
import {heldCardInset, heldLineApart, heldLineRun, heldUnionSamples, heldVisible} from '../constants.js'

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

const extentOf = (points: readonly Point[]): Extent => ({
  left: Math.min(...points.map(point => point.x)),
  right: Math.max(...points.map(point => point.x)),
  top: Math.min(...points.map(point => point.y)),
  bottom: Math.max(...points.map(point => point.y)),
})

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
 * The cards among `cards` (besides `from` and `to`) a course (`points`) passes through: only those that reach its
 * extent are looked at point by point.
 */
function passedThrough<T extends Box & {id: string}>(points: readonly Point[], cards: readonly T[], from: string, to: string): T[] {
  if (!points.length) return []
  const extent = extentOf(points)
  return cards.filter(card => card.id !== from && card.id !== to && reaches(card, extent) && points.some(point => inside(card, point)))
}

/**
 * The progress values at which the held union's moves are read: across each move into or out of a stage that holds it
 * (`held`, by index into `stages`), both ends included. While it is held it stands still, which `heldRoutesCross`
 * checks whatever is visible when.
 */
export function heldSamples(stages: readonly GraphLayout[], moves: readonly MoveWindow[], held: GraphLayout): number[] {
  const samples: number[] = []
  for (const [index, move] of moves.entries()) {
    const holds = [stages[index], stages[index + 1]].filter(stage => stage === held).length
    if (holds !== 1) continue
    const start = move.time - move.radius,
      end = move.time + move.radius
    for (let step = 0; step <= heldUnionSamples; step++) samples.push(start + ((end - start) * step) / heldUnionSamples)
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
    for (const card of passedThrough(sampleSpline(route), against, edge.from, edge.to)) {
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
      for (const card of passedThrough(sampleSpline(edge.points), against, edge.fromId, edge.toId)) {
        for (const id of moved.has(card.id) ? [...own, card.id] : own) involved.add(id)
      }
    }
  }
  return involved
}

/**
 * The cards `moved` whose routes, drawn again in the held union (`held`), run along a route drawn differently (`looks`,
 * each route's look by its key) for more than `heldLineRun`, as each other route's own run: whichever is painted last
 * would hide the other, as the union's own routes, laid out on tracks apart, never do. Routes drawn alike may share a
 * course (a trunk), and routes that only meet or cross run along one another briefly.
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
    const points = own.length ? sampleSpline(route, 1) : []
    return points.length ? [{key, own, points, extent: extentOf(points)}] : []
  })
  if (!kept.length) return involved
  // The other routes near any kept one, their points by cell.
  const near = (extent: Extent) =>
    kept.some(
      route =>
        extent.left <= route.extent.right + heldLineApart &&
        extent.right >= route.extent.left - heldLineApart &&
        extent.top <= route.extent.bottom + heldLineApart &&
        extent.bottom >= route.extent.top - heldLineApart,
    )
  const cell = (x: number, y: number) => `${Math.floor(x / heldLineApart)},${Math.floor(y / heldLineApart)}`
  const grid = new Map<string, {key: string; point: Point}[]>()
  for (const [key, route] of held.routes) {
    const points = sampleSpline(route, 1)
    if (!points.length || !near(extentOf(points))) continue
    for (const point of points) grid.set(cell(point.x, point.y), [...(grid.get(cell(point.x, point.y)) ?? []), {key, point}])
  }
  // The routes drawn otherwise than `key` that a point lies along.
  const along = (key: string, point: Point) => {
    const found = new Set<string>()
    const [cx, cy] = [Math.floor(point.x / heldLineApart), Math.floor(point.y / heldLineApart)]
    for (let dx = -1; dx <= 1; dx++) {
      for (let dy = -1; dy <= 1; dy++) {
        for (const other of grid.get(`${cx + dx},${cy + dy}`) ?? []) {
          if (other.key === key || looks.get(other.key) === looks.get(key)) continue
          if (Math.hypot(other.point.x - point.x, other.point.y - point.y) < heldLineApart) found.add(other.key)
        }
      }
    }
    return found
  }
  for (const {key, own, points} of kept) {
    // How far this route has run along each other route, up to this point.
    let runs = new Map<string, number>()
    for (const point of points) {
      const next = new Map<string, number>()
      for (const other of along(key, point)) next.set(other, (runs.get(other) ?? 0) + 1)
      runs = next
      if ([...runs.values()].some(run => run > heldLineRun)) {
        for (const id of own) involved.add(id)
        break
      }
    }
  }
  return involved
}
