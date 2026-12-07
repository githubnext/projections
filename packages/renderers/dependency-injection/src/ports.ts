// Where arrows down to cards below leave and arrive: shared by the router (`routeLinks`) and the layout's estimates of
// the room those arrows need (`wrap-gaps.ts`), so both place every arrow alike.
import {spreadPorts} from '@githubnext/projections-renderer-kit'

/** A downward arrow, as its ports are placed: its key, its cards, their centres across and how it is drawn. */
export interface PortedArrow {
  key: string
  fromId: string
  toId: string
  from: {x: number}
  to: {x: number}
  /** Its change (removed, added, unchanged…): arrows drawn differently leave from ports of their own. */
  status: string
}

/**
 * Where arrows leave a card that sends arrows drawn differently (removed, added, plain…) down to cards below: from ports
 * of their own, so none runs on another's trunk, hidden under it. Each change's arrows heading one way (left, straight
 * down or right) leave together, those heading left from the ports on the left and those heading right from the right,
 * each side in the order their targets lie, spread as the kit's `spreadPorts` spreads them. Arrows of a card that sends
 * them all alike are missing: they leave from the middle of its bottom, as one trunk.
 */
export function departurePorts(arrows: readonly PortedArrow[], widthOf: (id: string) => number): Map<string, number> {
  const heading = (arrow: PortedArrow) => {
    const offset = arrow.to.x - arrow.from.x
    return Math.abs(offset) < widthOf(arrow.fromId) / 2 ? 0 : Math.sign(offset)
  }
  const leaving = new Map<string, PortedArrow[]>()
  for (const arrow of arrows) leaving.set(arrow.fromId, [...(leaving.get(arrow.fromId) ?? []), arrow])
  const departure = new Map<string, number>()
  for (const [id, list] of leaving) {
    if (new Set(list.map(arrow => arrow.status)).size < 2) continue
    const bundles = new Map<string, {way: number; group: PortedArrow[]}>()
    for (const arrow of list) {
      const key = `${heading(arrow)}\u0000${arrow.status}`
      bundles.set(key, {way: heading(arrow), group: [...(bundles.get(key)?.group ?? []), arrow]})
    }
    const toward = (group: readonly PortedArrow[]) => group.reduce((sum, arrow) => sum + arrow.to.x, 0) / group.length
    const order = [...bundles].toSorted(([a, p], [b, q]) => p.way - q.way || toward(p.group) - toward(q.group) || (a < b ? -1 : 1))
    const offsets = spreadPorts(order.length, widthOf(id))
    order.forEach(([, {group}], index) => {
      for (const arrow of group) departure.set(arrow.key, arrow.from.x + (offsets[index] ?? 0))
    })
  }
  return departure
}

/**
 * Where arrows arrive on the top of the card they reach: spread evenly over a band centred on it (the kit's
 * `spreadPorts`), in the order they come from (`startOf`, where each leaves).
 */
export function arrivalPorts(
  arrows: readonly PortedArrow[],
  widthOf: (id: string) => number,
  startOf: (arrow: PortedArrow) => number,
): Map<string, number> {
  const arrivals = new Map<string, PortedArrow[]>()
  for (const arrow of arrows) arrivals.set(arrow.toId, [...(arrivals.get(arrow.toId) ?? []), arrow])
  const arrival = new Map<string, number>()
  for (const [id, list] of arrivals) {
    const ordered = list.toSorted((a, b) => startOf(a) - startOf(b) || (a.key < b.key ? -1 : 1))
    const offsets = spreadPorts(ordered.length, widthOf(id))
    ordered.forEach((arrow, index) => {
      arrival.set(arrow.key, arrow.to.x + (offsets[index] ?? 0))
    })
  }
  return arrival
}
