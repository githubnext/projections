// Whether a transition holding a union with cards kept in place draws a relationship through a card.
import type {Point} from '../edge-arrows.js'
import type {GraphLayout} from '../layout.js'
import type {GraphFrame} from '../graph-transition.js'
import type {Ends} from './timing.js'
import {sampleSpline} from '../splines.js'
import {heldCardInset, heldUnionSamples, heldVisible} from '../constants.js'

/** A move between two stages, on the transition's progress (see `LayoutMove`). */
export interface MoveWindow {
  time: number
  radius: number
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
    const start = move.time - move.radius,
      end = move.time + move.radius
    // Into or out of it: across the move. Between two of its stages it stands still.
    if (holds === 1) for (let step = 0; step <= heldUnionSamples; step++) samples.push(start + ((end - start) * step) / heldUnionSamples)
  }
  return samples.map(value => Math.min(1, Math.max(0, value)))
}

/** Whether a point is inside a box, centred and sized, by more than `heldCardInset`: touching its border isn't. */
function inside(box: Point & {width: number; height: number}, point: Point): boolean {
  return (
    point.x > box.x - box.width / 2 + heldCardInset &&
    point.x < box.x + box.width / 2 - heldCardInset &&
    point.y > box.y - box.height / 2 + heldCardInset &&
    point.y < box.y + box.height / 2 - heldCardInset
  )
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
    const points = sampleSpline(route)
    for (const card of against) {
      if (card.id === edge.from || card.id === edge.to || !points.some(point => inside(card, point))) continue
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
      const ends = [edge.fromId, edge.toId].filter(id => moved.has(id))
      const against = ends.length ? cards : movedCards
      if (!against.length) continue
      const points = sampleSpline(edge.points)
      for (const card of against) {
        if (card.id === edge.fromId || card.id === edge.toId || !points.some(point => inside(card, point))) continue
        for (const id of moved.has(card.id) ? [...ends, card.id] : ends) involved.add(id)
      }
    }
  }
  return involved
}
