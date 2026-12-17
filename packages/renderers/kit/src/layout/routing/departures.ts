// Where routes leave a card when they are drawn differently: a port for each way of drawing them.
import {portInset, portSpacing, spreadPorts} from '../../routes/ports.js'
import {compareIds} from '../model.js'
import type {RoutingGeometry, Segment} from './context.js'
import {replan} from './segment.js'
import {drawnAs} from './keys.js'

/**
 * Routes out of one card that are drawn differently (`Segment.bundle`: removed, added, plain…) leave from ports of their
 * own, spread across its out face as the ports into a card are (see `spreadPorts`), so none runs on another's port and
 * trunk, hidden under it; routes drawn alike share a port, as one trunk. Each bundle's routes heading one way (toward
 * targets on one side, or straight on) leave together: those heading back take the ports on that side, those heading
 * forward the ports on the other, each side in the order its targets lie, so a bundle turning earlier never crosses
 * another's first leg (see `separateBundles`). Routes heading straight on keep the face's middle, so a route to the
 * card right under it still runs straight.
 */
export function leaveByBundle(
  segments: readonly Segment[],
  cards: ReadonlySet<string>,
  ctx: Pick<RoutingGeometry, 'along' | 'across' | 'at' | 'box' | 'breadth' | 'outPort'>,
): void {
  const {along, across, at, box, breadth, outPort} = ctx
  const leaving = new Map<string, Segment[]>()
  for (const segment of segments) {
    if (cards.has(segment.from)) leaving.set(segment.from, [...(leaving.get(segment.from) ?? []), segment])
  }
  for (const [from, list] of leaving) {
    if (new Set(list.map(drawnAs)).size < 2) continue
    const middle = across(box(from))
    // The way a route heads: toward targets before the card's middle, straight on, or past it.
    const heading = (segment: Segment) => {
      const offset = across(box(segment.to)) - middle
      return Math.abs(offset) < breadth(from) / 2 ? 0 : Math.sign(offset)
    }
    const groups = new Map<string, {way: number; group: Segment[]}>()
    for (const segment of list) {
      const id = `${heading(segment)}\u0000${drawnAs(segment)}`
      groups.set(id, {way: heading(segment), group: [...(groups.get(id)?.group ?? []), segment]})
    }
    const toward = (group: readonly Segment[]) => group.reduce((sum, segment) => sum + across(box(segment.to)), 0) / group.length
    const order = [...groups].toSorted(([a, p], [b, q]) => p.way - q.way || toward(p.group) - toward(q.group) || compareIds(a, b))
    const offsets = bundlePorts(
      order.map(([, {way}]) => way),
      breadth(from),
    )
    const face = along(outPort(from))
    for (const [index, [, {group}]] of order.entries()) {
      for (const segment of group) replan(segment, {start: at(face, middle + (offsets[index] ?? 0))})
    }
  }
}

/**
 * Ports for groups of routes heading back (-1), straight on (0) or forward (1), in that order: spread over the face (see
 * `spreadPorts`), or with one group heading straight on, that group in the middle and the others stepping out to their
 * own sides of it, nearest first.
 */
function bundlePorts(headings: readonly number[], length: number): number[] {
  const straight = headings.filter(heading => heading === 0).length
  if (straight !== 1) return spreadPorts(headings.length, length)
  const back = headings.filter(heading => heading < 0).length
  const forward = headings.length - back - 1
  const step = Math.min(portSpacing, Math.max(0, length / 2 - portInset) / Math.max(1, back, forward))
  return headings.map((heading, index) => (heading === 0 ? 0 : (index - back) * step))
}
