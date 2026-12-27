// How a transition's moves read relationships kept on one course (see `steadyRoutes`): when, and whether a route moving
// past one lies along it mid-move.
import type {GraphLayout} from '../layout.js'
import type {GraphFrame} from '../graph-transition.js'
import {samePoint} from '../tolerance.js'
import {heldEaseSlope, heldLineApart, heldLineSweepMost, heldSweepMost, heldSweepStep, heldUnionSamples} from '../constants.js'
import {steadyFrames} from './constants.js'
import {extentOf, linesTravel, type Extent} from './held-lines.js'
import type {MoveWindow} from './held-crossings.js'
import {heldLinesDrawn, heldLinesSettled, mergeLines} from './held-routes.js'
import type {Course} from './steady-courses.js'

/** What a transition needs to read its moves: its moves, which routes each redraws, and its frames. */
export interface Moves {
  moves: readonly MoveWindow[]
  redrawnBy: (before: GraphLayout, after: GraphLayout, move: MoveWindow) => ReadonlySet<string>
  frame: (stages: readonly GraphLayout[]) => (progress: number) => GraphFrame
}

/**
 * How far the cards that move from `from` to `to` passing within `heldLineApart` of one of `reach` (kept courses'
 * extents) travel, at most: the others never come near them.
 */
function nearSweep(from: GraphLayout, to: GraphLayout, reach: readonly Extent[]): number {
  let furthest = 0
  for (const [id, point] of from.points) {
    const [next, size] = [to.points.get(id), to.sizes.get(id) ?? from.sizes.get(id)]
    if (!next || !size || from.groups.has(id) || samePoint(point, next)) continue
    const swept = {
      left: Math.min(point.x, next.x) - size.width / 2 - heldLineApart,
      right: Math.max(point.x, next.x) + size.width / 2 + heldLineApart,
      top: Math.min(point.y, next.y) - size.height / 2 - heldLineApart,
      bottom: Math.max(point.y, next.y) + size.height / 2 + heldLineApart,
    }
    const meets = reach.some(
      each => each.left <= swept.right && each.right >= swept.left && each.top <= swept.bottom && each.bottom >= swept.top,
    )
    if (meets) furthest = Math.max(furthest, Math.hypot(next.x - point.x, next.y - point.y))
  }
  return furthest
}

/** Courses to keep relationships on, by route key. */
export type Picks = ReadonlyMap<string, Course>

/**
 * The progress values at which to read the moves between `tried` (the stages with `picks` kept on their courses) for a
 * route moving along one of them, or a card moving through one: each move as `heldSamples` reads the held union's, but
 * only for the cards and routes that move near a kept course (the rest can't reach it; a route the move redraws keeps
 * one layout's course). A move with none is not read. Undefined when a move is too long to read
 * closely enough, or the moves need more than `steadyFrames` frames in all: nothing is kept then.
 */
export function moveSamples(picks: Picks, tried: readonly GraphLayout[], looks: ReadonlyMap<string, string>, {moves, redrawnBy}: Moves) {
  const near = [...picks].map(([key, course]) => ({route: course.route, look: looks.get(key) ?? ''}))
  const reach = near.map(line => extentOf(line.route))
  const samples = new Set<number>()
  for (const [index, move] of moves.entries()) {
    const [from, to] = [tried[index], tried[index + 1]]
    if (!from || !to || from === to) continue
    const sweep = nearSweep(from, to, reach),
      travel = linesTravel(from, to, near, looks, redrawnBy(from, to, move))
    if (!sweep && !travel) continue
    const [cards, lines] = [Math.ceil((sweep * heldEaseSlope) / heldSweepStep), Math.ceil((travel * heldEaseSlope) / heldLineApart)]
    if (cards > heldSweepMost || lines > heldLineSweepMost) return undefined
    const count = Math.max(heldUnionSamples, cards, lines)
    const start = move.time - move.radius,
      end = move.time + move.radius
    for (let step = 0; step <= count; step++) samples.add(Math.min(1, Math.max(0, start + ((end - start) * step) / count)))
  }
  return samples.size > steadyFrames ? undefined : [...samples].toSorted((a, b) => a - b)
}

/**
 * Whether, kept on their courses (`picks`, in `tried`, the stages with them), a relationship is drawn through a card or
 * along a route drawn differently (`looks`) at any of the frames `at` that the stages as they were (`current`) don't
 * already draw it along, or at rest: a route moving past it mid-move can lie along it though every layout keeps them
 * apart, as `heldLinesDrawn` reads the held union.
 */
export function linesClash(
  picks: Picks,
  current: readonly GraphLayout[],
  tried: readonly GraphLayout[],
  at: readonly number[],
  looks: ReadonlyMap<string, string>,
  frame: Moves['frame'],
): boolean {
  if (!at.length) return false
  const keys = new Set(picks.keys())
  const [first, last] = [tried[0], tried.at(-1)]
  const settled = first && last ? heldLinesSettled(first, last, keys, looks) : new Map<string, Set<string>>()
  // What the transition already drew them along only matters once the trial draws them along something.
  if (!heldLinesDrawn(frame(tried), keys, at, looks, settled).crossing.size) return false
  const passing = mergeLines(settled, ...heldLinesDrawn(frame(current), keys, at, looks).along)
  return heldLinesDrawn(frame(tried), keys, at, looks, passing).crossing.size > 0
}
