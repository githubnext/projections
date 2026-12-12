// Whether a transition holding a union with cards kept in place draws a relationship through a card.
import type {Point} from '../edge-arrows.js'
import type {GraphLayout} from '../layout.js'
import type {GraphFrame, TransitionNode} from '../graph-transition.js'
import {sampleSpline} from '../splines.js'
import {heldCardInset, heldUnionSamples, heldVisible} from '../constants.js'

/** A move between two stages, on the transition's progress (see `LayoutMove`). */
export interface MoveWindow {
  time: number
  radius: number
}

/**
 * The progress values at which the held union's moves are read: across each move into or out of a stage that holds it
 * (`held`, by index into `stages`), both ends included, and once while it is held between them.
 */
export function heldSamples(stages: readonly GraphLayout[], moves: readonly MoveWindow[], held: GraphLayout): number[] {
  const samples: number[] = []
  for (const [index, move] of moves.entries()) {
    const holds = [stages[index], stages[index + 1]].filter(stage => stage === held).length
    const start = move.time - move.radius,
      end = move.time + move.radius
    // Into or out of it: across the move. Between two of its stages: once, as it holds still.
    if (holds === 1) for (let step = 0; step <= heldUnionSamples; step++) samples.push(start + ((end - start) * step) / heldUnionSamples)
    else if (holds === 2) samples.push(move.time)
  }
  return samples.map(value => Math.min(1, Math.max(0, value)))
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
  const inside = (card: TransitionNode, point: Point) =>
    point.x > card.x - card.width / 2 + heldCardInset &&
    point.x < card.x + card.width / 2 - heldCardInset &&
    point.y > card.y - card.height / 2 + heldCardInset &&
    point.y < card.y + card.height / 2 - heldCardInset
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
