// A card's self-loops: small arcs on its side, and the room ELK leaves beside it for them.
import {arrowHeadReach} from '../arrowhead.js'
import {joinSplines, lineSpline} from '../splines.js'
import {compareIds} from './model.js'
import {columnGap, nodeSpacing} from './placement.js'
import {cyclePorts, type CycleRouting, type Frame} from './cycle-frame.js'
import type {ElkInput} from './elk-input.js'

/** How far a card's first self-loop's ends lie either side of its middle. */
const loopHalf = 8
/** How far a card's first self-loop reaches out from it before it turns back: room for its arrowhead's lead-in. */
const loopReach = arrowHeadReach + 3
/**
 * How far apart a card's self-loops are: each further one's ends lie this much further either side of the middle and it
 * reaches this much further out, so its stubs, arrowhead and arc stay clear of the loops inside it.
 */
const loopSpacing = 6
/** Space a self-loop keeps from a neighbouring card. */
const loopClearance = 10
/** How far a self-loop's ends stay from its card's corners. */
const loopInset = 4

/** How far `count` nested self-loops reach past their card's face. */
const loopsReach = (count: number) => loopReach + loopHalf + 2 * (count - 1) * loopSpacing

/**
 * How much more room each card with self-loops needs past the face they arc on than its neighbours already keep, by
 * card ID: ELK's spacing between cards, or top to bottom without boundaries the route channel between the grid's
 * columns (`columnGap`). ELK lays the card out that much broader on that side alone, its ports where the card's own
 * middle is, and `layOut` gives the room back once every card is placed.
 */
export function loopRooms(input: Pick<ElkInput, 'loops' | 'direction' | 'groups'>): Map<string, number> {
  const kept = input.direction === 'DOWN' && !input.groups.size ? columnGap : nodeSpacing
  const counts = new Map<string, number>()
  for (const edge of input.loops) counts.set(edge.from, (counts.get(edge.from) ?? 0) + 1)
  return new Map(
    [...counts].flatMap(([id, count]) => {
      const room = loopsReach(count) + loopClearance - kept
      return room > 0 ? [[id, Math.ceil(room)] as const] : []
    }),
  )
}

/**
 * Routes each self-loop as a small arc on its card's far side across the layers (the right, top to bottom), leaving and
 * re-entering that face either side of its middle with its arrowhead pointing back in. A card's loops nest, each further
 * one's ends further from the middle and reaching further out, so no two share a stub, an arrowhead or a course.
 * Returns how far across the layers they reach.
 */
export function routeSelfLoops(input: CycleRouting, frame: Frame): {across: number} {
  const {boxes, routes, ports} = input
  const {at, along, span} = frame
  let reach = -Infinity
  const byCard = new Map<string, CycleRouting['loops'][number][]>()
  for (const edge of input.loops) if (boxes.has(edge.from)) byCard.set(edge.from, [...(byCard.get(edge.from) ?? []), edge])
  for (const [id, loops] of byCard) {
    const box = boxes.get(id)
    if (!box) continue
    const {a0, a1, c1: face} = span(box)
    const middle = along(box)
    // Nested loops keep inside the face's corners: closer together when a card is short.
    const room = (a1 - a0) / 2 - loopInset - loopHalf
    const step = loops.length > 1 ? Math.min(loopSpacing, room / (loops.length - 1)) : 0
    const ordered = loops.toSorted(
      (a, b) => compareIds(a.bundle ?? '', b.bundle ?? '') || compareIds(a.kind, b.kind) || compareIds(a.id, b.id),
    )
    for (const [nth, edge] of ordered.entries()) {
      const half = loopHalf + nth * step
      const out = face + loopReach + nth * loopSpacing
      // A half circle's cubic handles are 0.5523 of its radius.
      const k = 0.5523 * half
      const route = joinSplines(
        joinSplines(lineSpline(at(middle - half, face), at(middle - half, out)), [
          at(middle - half, out),
          at(middle - half, out + k),
          at(middle - k, out + half),
          at(middle, out + half),
          at(middle + k, out + half),
          at(middle + half, out + k),
          at(middle + half, out),
        ]),
        lineSpline(at(middle + half, out), at(middle + half, face)),
      )
      routes.set(edge.id, route)
      ports.set(edge.id, cyclePorts(route, box, box))
      reach = Math.max(reach, out + half)
    }
  }
  return {across: reach}
}
