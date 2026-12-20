// The union a transition holds between its first and last steps, without moving a card one way that the last step
// moves straight back.
import type {Point} from '../edge-arrows.js'
import type {GraphLayout} from '../layout.js'
import type {GraphFrame} from '../graph-transition.js'
import {followEndpoints} from '../follow-endpoints.js'
import {heldUnionAttempts, heldUnionMost} from '../constants.js'
import {heldCrossings, heldRoutesCross, heldRoutesOverlap, heldSamples, type MoveWindow} from './held-crossings.js'
import {heldLinesClash, heldLinesDrawn, heldLinesSettled, heldRoutes, mergeLines} from './held-routes.js'
import {linesTravel} from './held-lines.js'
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
 * towards where it ends, if at all. At most `heldUnionMost` cards are kept, the furthest from their place first. A card
 * in a boundary or a block, a boundary itself, an end of a route through a
 * shared-prerequisite junction, a card in `skip`, and any card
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
  // A route through a shared-prerequisite junction moves with every other route through it, which a card kept alone
  // would split from it.
  for (const key of union.shared) {
    const edge = ends.get(key)
    if (edge) contained.add(edge.from).add(edge.to)
  }
  // The cards to keep, the furthest from their place first: at most `heldUnionMost`, so a layout that would move many
  // cards (where the union differs from both revisions throughout) costs little and changes little.
  const candidates = [...union.points].flatMap(([id, point]) => {
    const was = before.points.get(id),
      will = after.points.get(id)
    if (!was || !will || union.groups.has(id) || contained.has(id) || skip.has(id)) return []
    const kept: Point = {x: between(point.x, was.x, will.x), y: between(point.y, was.y, will.y)}
    const away = Math.hypot(kept.x - point.x, kept.y - point.y)
    return away > 0 ? [{id, kept, away}] : []
  })
  let held = union
  for (const {id, kept} of candidates.toSorted((a, b) => b.away - a.away).slice(0, heldUnionMost)) {
    const candidate = {...held, points: new Map(held.points).set(id, kept)}
    // Nothing overlaps where it is kept, and neither step passes a card through another to get it there.
    const clear =
      !moveCollides(candidate, {...candidate}, id) && !moveCollides(before, candidate, id) && !moveCollides(candidate, after, id)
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

/**
 * Holds `stages`' union (`union`, between the first and last) as `heldUnion` keeps it, and keeps only the cards whose
 * relationships the transition (`frame`, built from stages) then never draws through a card, and through which none
 * passes, and that never runs along a relationship drawn differently (`looks`, each route's look by its key): while it
 * is held, whatever is drawn when (`heldRoutesCross`, `heldRoutesOverlap`), and across each move into and out of it
 * (`moves`, see `heldSamples`). Then the relationships both ends draw alike between cards that stay put keep that
 * route throughout (`heldRoutes`), on the same terms; `redrawn` is the routes the transition redraws over a move
 * between two layouts (in its window) rather than morphing them.
 */
export function holdUnion(
  stages: GraphLayout[],
  union: GraphLayout,
  ends: ReadonlyMap<string, Ends>,
  axis: Point,
  moves: readonly MoveWindow[],
  looks: ReadonlyMap<string, string>,
  frame: (stages: readonly GraphLayout[]) => (progress: number) => GraphFrame,
  redrawn: (before: GraphLayout, after: GraphLayout, move: MoveWindow) => ReadonlySet<string> = () => new Set(),
): void {
  const [first, last] = [stages[0], stages.at(-1)]
  if (!first || !last || stages.length <= 2) return
  const held = keepCards(stages, union, first, last, ends, axis, moves, looks, frame)
  if (held) keepRoutes(stages, held, first, last, ends, moves, looks, frame, redrawn)
}

/** The routes a transition (`frame`) draws at a progress value, clamped to the timeline. */
const drawnRoutes = (frame: (progress: number) => GraphFrame) => (progress: number) =>
  new Set(frame(Math.min(1, Math.max(0, progress))).edges.map(edge => edge.key))

/** `stages` with each stage between the first and last that is `from` replaced by `to`. */
const replaced = (stages: readonly GraphLayout[], from: GraphLayout, to: GraphLayout) =>
  stages.map((stage, index) => (index > 0 && index < stages.length - 1 && stage === from ? to : stage))

/**
 * Keeps cards in the held union (see `holdUnion`), replacing it in `stages`. Returns what is held then (the union itself
 * when no card is kept), or undefined when a move is too long to read closely enough to hold anything.
 */
function keepCards(
  stages: GraphLayout[],
  union: GraphLayout,
  first: GraphLayout,
  last: GraphLayout,
  ends: ReadonlyMap<string, Ends>,
  axis: Point,
  moves: readonly MoveWindow[],
  looks: ReadonlyMap<string, string>,
  frame: (stages: readonly GraphLayout[]) => (progress: number) => GraphFrame,
): GraphLayout | undefined {
  const skip = new Set<string>()
  // The checks on the held union alone first, which are cheap, until it passes them; then the transition's frames.
  for (let attempt = 0; attempt < heldUnionAttempts; attempt++) {
    const held = heldUnion(union, first, last, ends, axis, skip)
    if (held === union) return union
    const moved = new Set([...held.points].filter(([id, point]) => union.points.get(id) !== point).map(([id]) => id))
    const still = new Set([...heldRoutesCross(held, moved, ends), ...heldRoutesOverlap(held, moved, ends, looks)])
    const trial = replaced(stages, union, held)
    const samples = heldSamples(trial, moves, held)
    // Moves too long to read closely enough: the union stays as it is.
    if (!samples) return undefined
    const crossing = still.size ? still : heldCrossings(frame(trial), moved, samples)
    if (!crossing.size) {
      stages.splice(0, stages.length, ...trial)
      return held
    }
    for (const id of crossing) skip.add(id)
  }
  return union
}

/**
 * Keeps the routes `heldRoutes` finds in the held union (`held`), replacing it in `stages`: only those the transition
 * then never draws through a card or along a route drawn differently while it shows them, held (`heldLinesClash`) or
 * across a move into or out of it (`heldLinesDrawn`).
 */
function keepRoutes(
  stages: GraphLayout[],
  held: GraphLayout,
  first: GraphLayout,
  last: GraphLayout,
  ends: ReadonlyMap<string, Ends>,
  moves: readonly MoveWindow[],
  looks: ReadonlyMap<string, string>,
  frame: (stages: readonly GraphLayout[]) => (progress: number) => GraphFrame,
  redrawn: (before: GraphLayout, after: GraphLayout, move: MoveWindow) => ReadonlySet<string>,
): void {
  const skip = new Set<string>()
  for (let attempt = 0; attempt < heldUnionAttempts; attempt++) {
    const routed = heldRoutes(held, first, last, ends, skip)
    if (routed === held) return
    const kept = new Set([...routed.routes].filter(([key, route]) => held.routes.get(key) !== route).map(([key]) => key))
    const trial = replaced(stages, held, routed)
    // Read closely enough that no route moving near a held one passes along it between two frames.
    const near = [...kept].flatMap(key => {
      const route = routed.routes.get(key)
      return route ? [{route, look: looks.get(key) ?? ''}] : []
    })
    // Only routes drawn at either end of a move are drawn during it: they fade in or out once each, and a redrawn one
    // keeps one layout's course.
    const drawnAt = drawnRoutes(frame(trial))
    const samples = heldSamples(trial, moves, routed, (from, to, move) => {
      const drawn = new Set([...drawnAt(move.time - move.radius), ...drawnAt(move.time + move.radius)])
      const unmorphed = new Set([...from.routes.keys()].filter(key => redrawn(from, to, move).has(key) || !drawn.has(key)))
      return linesTravel(from, to, near, looks, unmorphed)
    })
    if (!samples) return
    // What a held route already runs along unheld is no new overlap: at rest, where the router laid it out, and, while a
    // move passes routes by, during the moves. The hold itself stands still: only what it runs along at rest is let be.
    const settled = heldLinesSettled(first, last, kept, looks)
    const passing = mergeLines(settled, ...heldLinesDrawn(frame(stages), kept, samples, looks).along)
    const drawing = heldLinesDrawn(frame(trial), kept, samples, looks, passing)
    const crossing = new Set([...drawing.crossing, ...heldLinesClash(routed, kept, looks, drawing, settled)])
    if (!crossing.size) {
      stages.splice(0, stages.length, ...trial)
      return
    }
    for (const key of crossing) skip.add(key)
  }
}
