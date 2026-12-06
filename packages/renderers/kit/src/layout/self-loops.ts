// A card's self-loops: small arcs on its side, and the room ELK leaves beside it for them.
import {arrowHeadReach} from '../arrowhead.js'
import {joinSplines, lineSpline} from '../splines.js'
import {compareIds} from './model.js'
import {nodeSpacing} from './placement.js'
import {cyclePorts, type CycleRouting, type Frame} from './cycle-frame.js'
import type {ElkInput} from './elk-input.js'

/** How far a self-loop's ends lie either side of its card's middle. */
const loopHalf = 8
/** How far a self-loop reaches out from its card before it turns back: room for its arrowhead's lead-in. */
const loopReach = arrowHeadReach + 3
/** How much further out each further self-loop of one card reaches. */
export const loopSpacing = 8
/** Space a self-loop keeps from a neighbouring card. */
const loopClearance = 10

/**
 * How much further than ELK's spacing between cards each card with self-loops must keep its neighbours, by card ID: room
 * for its loops and their clearance on the side they arc on. ELK lays it out that much broader on both sides, which
 * keeps its ports in the middle. Top to bottom without boundaries, cards go on a grid whose columns leave a route
 * channel between them that holds a loop, so they need none.
 */
export function loopRooms(input: Pick<ElkInput, 'loops' | 'direction' | 'groups'>): Map<string, number> {
  if (input.direction === 'DOWN' && !input.groups.size) return new Map()
  const counts = new Map<string, number>()
  for (const edge of input.loops) counts.set(edge.from, (counts.get(edge.from) ?? 0) + 1)
  return new Map(
    [...counts].map(([id, count]) => [id, Math.max(0, loopReach + loopHalf + (count - 1) * loopSpacing + loopClearance - nodeSpacing)]),
  )
}

/**
 * Routes each self-loop as a small arc on its card's far side across the layers (the right, top to bottom), leaving and
 * re-entering that face either side of its middle with its arrowhead pointing back in, a card's further loops each
 * further out. Returns how far across the layers they reach.
 */
export function routeSelfLoops(input: CycleRouting, frame: Frame): {across: number} {
  const {boxes, routes, ports} = input
  const {at, along, span} = frame
  let reach = -Infinity
  const looped = new Map<string, number>()
  for (const edge of input.loops.toSorted((a, b) => compareIds(a.from, b.from) || compareIds(a.kind, b.kind) || compareIds(a.id, b.id))) {
    const box = boxes.get(edge.from)
    if (!box) continue
    const nth = looped.get(edge.from) ?? 0
    looped.set(edge.from, nth + 1)
    const face = span(box).c1,
      middle = along(box)
    const out = face + loopReach + nth * loopSpacing
    // A half circle's cubic handles are 0.5523 of its radius.
    const k = 0.5523 * loopHalf
    const route = joinSplines(
      joinSplines(lineSpline(at(middle - loopHalf, face), at(middle - loopHalf, out)), [
        at(middle - loopHalf, out),
        at(middle - loopHalf, out + k),
        at(middle - k, out + loopHalf),
        at(middle, out + loopHalf),
        at(middle + k, out + loopHalf),
        at(middle + loopHalf, out + k),
        at(middle + loopHalf, out),
      ]),
      lineSpline(at(middle + loopHalf, out), at(middle + loopHalf, face)),
    )
    routes.set(edge.id, route)
    ports.set(edge.id, cyclePorts(route, box, box))
    reach = Math.max(reach, out + loopHalf)
  }
  return {across: reach}
}
