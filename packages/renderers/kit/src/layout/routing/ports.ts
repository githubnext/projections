// Ports on a card's in face for the routes into it.
import {portInset, spreadPorts} from '../../routes/ports.js'
import {hubPortSpacing} from '../../graph-canvas/fan-in.js'
import {compareIds} from '../model.js'
import {routing, type RoutingContext, type RoutingGeometry, type RoutingState, type Segment} from './context.js'
import {replan} from './segment.js'
import {build} from './build.js'
import {layoutEpsilon} from '../../constants.js'

/** The ports pass (see `passes`): every route into a card gets a port, in the order the routes leave their sources. */
export function assignPorts(geometry: RoutingGeometry, state: RoutingState): RoutingState {
  const ctx = routing(geometry, state)
  for (const [target, list] of state.incoming) assign(ctx, target, byLeaving(ctx, list))
  return state
}

/**
 * Ports for the routes into one card, in the given order (where they
 * approach from): spread evenly across its in face, dividing it into equal
 * parts (two routes enter at its thirds), never closer than `portInset` to
 * its corners (see `spreadPorts`), so converging routes keep their order,
 * their arrowheads stand well apart, and a lone route arrives in the middle.
 * Relationships drawn as one labelled arrow (`Segment.merge`) are one route
 * here: they share a port, the one their first takes in the order.
 */
export function assign(ctx: RoutingContext, target: string, ordered: readonly Segment[]): void {
  const {across, at, box, breadth, inFace} = ctx
  const middle = across(box(target))
  // One port for each route, or each group of routes drawn as one arrow, in the order of its first.
  const groups: Segment[][] = []
  const groupOf = new Map<string, Segment[]>()
  for (const segment of ordered) {
    const known = segment.merge === undefined ? undefined : groupOf.get(segment.merge)
    if (known) {
      known.push(segment)
      continue
    }
    const group = [segment]
    groups.push(group)
    if (segment.merge !== undefined) groupOf.set(segment.merge, group)
  }
  const offsets = ctx.input.blocks?.has(target)
    ? blockPorts(
        groups.map(([first]) => across(first!.start) - middle),
        breadth(target),
      )
    : spreadPorts(groups.length, breadth(target), breadth(target) / (groups.length + 1))
  for (const [index, group] of groups.entries()) {
    const end = at(inFace(target), middle + (offsets[index] ?? 0))
    for (const segment of group) {
      const moved = !segment.end || Math.hypot(segment.end.x - end.x, segment.end.y - end.y) > layoutEpsilon
      replan(segment, {end})
      // A route already built follows its port.
      if (moved && segment.route) build(ctx, segment)
    }
  }
}

/** Routes into one card in the order they leave their sources, as `assign` first places their ports. */
export function byLeaving(ctx: RoutingContext, list: readonly Segment[]): Segment[] {
  const key = (segment: Segment) => ctx.across(segment.start)
  return list.toSorted((a, b) => key(a) - key(b) || compareIds(a.key, b.key))
}

/**
 * Ports on a block's in face (see `GraphLayout.blocks`), as offsets from its middle: each route enters across from where
 * it leaves its source, so it runs straight wherever its source is over the block, kept `portInset` from the face's ends
 * and `hubPortSpacing` apart in their order.
 */
function blockPorts(wanted: readonly number[], length: number): number[] {
  const reach = Math.max(0, length / 2 - portInset)
  const spread: number[] = []
  for (const offset of wanted) {
    spread.push(Math.max(Math.max(-reach, Math.min(reach, offset)), (spread.at(-1) ?? -Infinity) + hubPortSpacing))
  }
  // Pushed past the far end, they close up from it.
  const closed: number[] = []
  for (const offset of spread.toReversed()) closed.unshift(Math.min(offset, (closed[0] ?? reach + hubPortSpacing) - hubPortSpacing))
  return closed
}
