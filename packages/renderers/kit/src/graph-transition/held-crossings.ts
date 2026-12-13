// Whether a transition holding a union with cards kept in place draws a relationship through a card, or along another.
import type {Point} from '../edge-arrows.js'
import type {GraphLayout} from '../layout.js'
import type {GraphFrame} from '../graph-transition.js'
import type {Ends} from './timing.js'
import {sampleSpline} from '../splines.js'
import {extentOf, routesAlong, type Extent} from './held-lines.js'
import {
  heldCardInset,
  heldEaseSlope,
  heldLineApart,
  heldLineSweepMost,
  heldSweepMost,
  heldSweepStep,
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
export function passedThrough<T extends Box & {id: string}>(points: readonly Point[], cards: readonly T[]): T[] {
  if (!points.length) return []
  const extent = extentOf(points)
  return cards.filter(card => reaches(card, extent) && points.some(point => inside(card, point)))
}

/**
 * The progress values at which the held union's moves are read: across each move into or out of a stage that holds it
 * (`held`, by index into `stages`), both ends included, close enough together that no card moves further than
 * `heldSweepStep` from one to the next, however its move eases (`heldEaseSlope`), so none can pass a route unseen
 * between two, nor a route that `lines` says travels that far (layout units) further than `heldLineApart`, so none passes
 * along a held one unseen; at least `heldUnionSamples` a move. Undefined when a move would need more than `heldSweepMost`
 * for its cards or `heldLineSweepMost` for those routes: they travel too far to read closely enough, so nothing is held. While it is held it stands still, which
 * `heldRoutesCross` checks whatever is visible when.
 */
export function heldSamples(
  stages: readonly GraphLayout[],
  moves: readonly MoveWindow[],
  held: GraphLayout,
  lines: (from: GraphLayout, to: GraphLayout, move: MoveWindow) => number = () => 0,
): number[] | undefined {
  const samples: number[] = []
  for (const [index, move] of moves.entries()) {
    const [from, to] = [stages[index], stages[index + 1]]
    if (!from || !to || [from, to].filter(stage => stage === held).length !== 1) continue
    let furthest = 0
    for (const [id, point] of from.points) {
      const next = to.points.get(id)
      if (next) furthest = Math.max(furthest, Math.hypot(next.x - point.x, next.y - point.y))
    }
    const sweep = Math.ceil((furthest * heldEaseSlope) / heldSweepStep),
      along = Math.ceil((lines(from, to, move) * heldEaseSlope) / heldLineApart)
    if (sweep > heldSweepMost || along > heldLineSweepMost) return undefined
    const count = Math.max(heldUnionSamples, sweep, along)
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

/**
 * The cards `moved` whose routes, drawn again in the held union (`held`), run along a route drawn differently (`looks`,
 * each route's look by its key): see `routesAlong`.
 */
export function heldRoutesOverlap(
  held: GraphLayout,
  moved: ReadonlySet<string>,
  ends: ReadonlyMap<string, Ends>,
  looks: ReadonlyMap<string, string>,
): Set<string> {
  const own = new Map<string, string[]>()
  for (const key of held.routes.keys()) {
    const edge = ends.get(key)
    const ids = edge ? [edge.from, edge.to].filter(id => moved.has(id)) : []
    if (ids.length) own.set(key, ids)
  }
  return new Set([...routesAlong(held.routes, own.keys(), looks)].flatMap(key => own.get(key) ?? []))
}
