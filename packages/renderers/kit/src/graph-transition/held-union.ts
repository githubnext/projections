// The union a transition holds between its first and last steps, without moving a card one way that the last step
// moves straight back.
import type {Point} from '../edge-arrows.js'
import type {GraphLayout} from '../layout.js'
import type {GraphFrame} from '../graph-transition.js'
import {followEndpoints, sampleSpline} from '../splines.js'
import {heldCardInset, heldUnionAttempts, heldUnionSamples, heldVisible} from '../constants.js'
import {moveCollides} from './collisions.js'
import {directRoute, smoothJoins} from './morph.js'
import type {Ends} from './timing.js'

/** A coordinate on one axis kept between two others: where it is, unless that's outside them. */
const between = (value: number, a: number, b: number) => Math.min(Math.max(a, b), Math.max(Math.min(a, b), value))

const none: ReadonlySet<string> = new Set()

/**
 * The union (`union`) to hold between a transition's first layout (`before`) and its last (`after`), with every card
 * all three place kept on each axis between where `before` and `after` put it. The union makes room for everything
 * the comparison brings, so a card whose children change (one leaves, another arrives) can sit somewhere in it that
 * neither revision does: moving there on the first step and back on the last would show a move the final state undoes
 * (`@acme/web` rising to the arriving package above it, then dropping back). Kept between its ends, it moves only
 * towards where it ends, if at all. A card in a boundary or a block, a boundary itself, a card in `skip`, and any card
 * whose kept place would make a move pass one card through another stays where the union puts it. The routes of a card
 * kept elsewhere (`ends`, each route's cards by its key) are drawn again between its cards as a frame draws them: the
 * same S where they have one, else the union's route moved with its ends. Returns `union` itself when no card moves.
 */
export function heldUnion(
  union: GraphLayout,
  before: GraphLayout,
  after: GraphLayout,
  ends: ReadonlyMap<string, Ends> = new Map(),
  axis: Point = {x: 0, y: 1},
  skip: ReadonlySet<string> = none,
): GraphLayout {
  const contained = new Set([...union.groups.values()].flat())
  for (const block of union.blocks.values()) for (const member of block.members) contained.add(member)
  let held = union
  for (const [id, point] of union.points) {
    const was = before.points.get(id),
      will = after.points.get(id)
    if (!was || !will || union.groups.has(id) || contained.has(id) || skip.has(id)) continue
    const kept: Point = {x: between(point.x, was.x, will.x), y: between(point.y, was.y, will.y)}
    if (kept.x === point.x && kept.y === point.y) continue
    const candidate = {...held, points: new Map(held.points).set(id, kept)}
    // Nothing overlaps where it is kept, and neither step passes a card through another to get it there.
    const clear = !moveCollides(candidate, {...candidate}) && !moveCollides(before, candidate) && !moveCollides(candidate, after)
    if (clear) held = candidate
  }
  if (held === union) return union
  const routes = new Map(union.routes)
  for (const [key, route] of union.routes) {
    const edge = ends.get(key)
    const source = edge && held.points.get(edge.from),
      target = edge && held.points.get(edge.to)
    if (!edge || !source || !target || (source === union.points.get(edge.from) && target === union.points.get(edge.to))) continue
    const moved = (id: string, now: Point): Point => {
      const then = union.points.get(id) ?? now
      return {x: now.x - then.x, y: now.y - then.y}
    }
    routes.set(
      key,
      directRoute(key, held, held, 0, source, target, axis) ??
        smoothJoins(followEndpoints(route, moved(edge.from, source), moved(edge.to, target))),
    )
  }
  return {...held, routes}
}

/** The cards `moved` that a relationship drawn through a card involves, in any of `samples` frames of `frame`. */
export function heldCrossings(frame: (progress: number) => GraphFrame, moved: ReadonlySet<string>): Set<string> {
  const involved = new Set<string>()
  for (let index = 0; index <= heldUnionSamples; index++) {
    const drawn = frame(index / heldUnionSamples)
    const cards = drawn.nodes.filter(node => !node.group && node.opacity > heldVisible)
    for (const edge of drawn.edges) {
      if (edge.containment || edge.opacity <= heldVisible) continue
      const points = sampleSpline(edge.points)
      for (const card of cards) {
        if (card.id === edge.fromId || card.id === edge.toId) continue
        const ids = [card.id, edge.fromId, edge.toId].filter(id => moved.has(id))
        if (!ids.length) continue
        const left = card.x - card.width / 2 + heldCardInset,
          right = card.x + card.width / 2 - heldCardInset,
          top = card.y - card.height / 2 + heldCardInset,
          bottom = card.y + card.height / 2 - heldCardInset
        if (points.some(point => point.x > left && point.x < right && point.y > top && point.y < bottom)) {
          for (const id of ids) involved.add(id)
        }
      }
    }
  }
  return involved
}

/**
 * Holds `stages`' union (`union`, between the first and last) as `heldUnion` keeps it, and keeps only the cards whose
 * routes the transition (`frame`, built from stages) then never draws through a card, or through which none passes.
 */
export function holdUnion(
  stages: GraphLayout[],
  union: GraphLayout,
  ends: ReadonlyMap<string, Ends>,
  axis: Point,
  frame: (stages: readonly GraphLayout[]) => (progress: number) => GraphFrame,
): void {
  const [first, last] = [stages[0], stages.at(-1)]
  if (!first || !last || stages.length <= 2) return
  const skip = new Set<string>()
  for (let attempt = 0; attempt < heldUnionAttempts; attempt++) {
    const held = heldUnion(union, first, last, ends, axis, skip)
    if (held === union) return
    const trial = stages.map((stage, index) => (index > 0 && index < stages.length - 1 && stage === union ? held : stage))
    const moved = new Set([...held.points].filter(([id, point]) => union.points.get(id) !== point).map(([id]) => id))
    const crossing = heldCrossings(frame(trial), moved)
    if (!crossing.size) {
      stages.splice(0, stages.length, ...trial)
      return
    }
    for (const id of crossing) skip.add(id)
  }
}
