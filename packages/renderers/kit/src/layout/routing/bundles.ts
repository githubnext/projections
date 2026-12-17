// Runs lying on one another in a shared gap: each bundle (routes leaving one port the same way) on its own track.
import {routeRadius} from '../../routes/s-bend.js'
import {trackSpacing} from '../../routes/tracks.js'
import {compareIds} from '../model.js'
import type {RoutingContext, Segment} from './context.js'
import {replan} from './segment.js'
import {build} from './build.js'
import type {Run} from './runs.js'
import {trial} from './trial.js'
import {bundleCrossings, relatedCrossings} from './bundle-crossings.js'
import {drawnAs, samePort, trunkKey} from './keys.js'
import {acceptance, accepts, spotless} from './objective.js'
import {bundleSwaps, positionTolerance} from '../../constants.js'

/**
 * Puts each bundle of a group of overlapping runs on its own track, `trackSpacing` apart, in the order that crosses
 * least; records how much wider the gap must grow (`crowding`) when the tracks don't fit.
 */
export function separateBundles(ctx: RoutingContext, all: readonly Segment[], runs: ReadonlyMap<Segment, Run>, group: Segment[]): void {
  const {along, across} = ctx
  // Routes leaving one port the same way are one bundle: a trunk on one track, parting as each turns to its target.
  const bundles = new Map<string, Segment[]>()
  for (const segment of group) {
    const id = trunkKey(segment.start, runs.get(segment)!.sign)
    bundles.set(id, [...(bundles.get(id) ?? []), segment])
  }
  if (bundles.size < 2) return
  // Where every member's run keeps full turns, and the room its tracks need side by side; the gap grows if short.
  const lowest = Math.max(...group.map(segment => along(segment.start) + segment.band![0] + routeRadius))
  const highest = Math.min(...group.map(segment => along(segment.start) + segment.band![1] - routeRadius))
  const need = (bundles.size - 1) * trackSpacing
  ctx.state.crowding = Math.max(ctx.state.crowding, need - (highest - lowest))
  // A bundle heading one way crosses the other's first leg unless the later-leaving one turns first.
  const key = (bundle: Segment[]) => {
    const run = runs.get(bundle[0]!)!
    return [run.sign > 0 ? 0 : 1, run.sign > 0 ? -across(bundle[0]!.start) : across(bundle[0]!.start)] as const
  }
  const order = [...bundles.values()].toSorted((a, b) => key(a)[0] - key(b)[0] || key(a)[1] - key(b)[1] || compareIds(a[0]!.key, b[0]!.key))
  const mean = group.reduce((sum, segment) => sum + runs.get(segment)!.along, 0) / group.length
  const middle = highest - lowest >= need ? Math.max(lowest + need / 2, Math.min(highest - need / 2, mean)) : (lowest + highest) / 2
  // A bundle whose port also launches a route through a corridor (which jogs where it must) stays on that jog, so the
  // two leave as one trunk; the others take tracks either side of it.
  const anchors = new Map(
    order.flatMap(bundle => {
      const anchor = bundle[0] && anchorOf(ctx, all, bundle[0])
      return anchor === undefined ? [] : [[bundle, anchor] as const]
    }),
  )
  const centreFor = () => {
    const anchored = order.findIndex(bundle => anchors.has(bundle))
    const anchor = anchors.get(order[anchored] ?? [])
    if (anchors.size !== 1 || anchor === undefined) return middle
    const centre = anchor - (anchored - (order.length - 1) / 2) * trackSpacing
    return centre - need / 2 >= lowest - positionTolerance && centre + need / 2 <= highest + positionTolerance ? centre : middle
  }
  // The route each segment was last built for here (see `place`).
  const built = new WeakMap<Segment, Segment['route']>()
  const place = () => {
    const centre = centreFor()
    for (const [index, bundle] of order.entries()) {
      for (const segment of bundle) {
        const run = centre + (index - (order.length - 1) / 2) * trackSpacing - along(segment.start)
        // A route already built for its run stays as it is: only the bundles that moved are built again.
        if (segment.run === run && segment.route && built.get(segment) === segment.route) continue
        replan(segment, {run})
        build(ctx, segment)
        built.set(segment, segment.route)
      }
    }
  }
  // Placed, and swapped, as a trial: every count below stops (undefined) once the polish budget is spent, and the
  // bundles then keep the order they have, the rule's unless a swap already helped, and nothing goes back.
  const related = relatedCrossings(ctx, all, group)
  const relatedBefore = related()
  trial(ctx, group, () => {
    place()
    if (relatedBefore === undefined) return true
    let best = bundleCrossings(ctx, order)
    if (best === undefined) return true
    // Neighbouring swaps until none helps; a very large bundle of runs keeps the rule's order.
    for (
      let round = 0;
      round < Math.min(order.length, bundleSwaps.rounds) && !spotless(best) && order.length <= bundleSwaps.most;
      round++
    ) {
      let improved = false
      for (let index = 0; index + 1 < order.length; index++) {
        ;[order[index], order[index + 1]] = [order[index + 1]!, order[index]!]
        place()
        const count = bundleCrossings(ctx, order)
        if (count !== undefined && accepts(acceptance.bundleOrder, best, count)) {
          best = count
          improved = true
        } else {
          ;[order[index], order[index + 1]] = [order[index + 1]!, order[index]!]
          place()
        }
        if (count === undefined) return true
      }
      if (!improved) break
    }
    // Runs drawn differently (a removed route and a plain one) stay apart even across a crossing: on one another, the
    // one painted under is hidden. Runs drawn alike go back if parting them crosses more.
    const drawnAlike = new Set(group.map(drawnAs)).size < 2
    const relatedAfter = drawnAlike ? related() : undefined
    return relatedAfter === undefined || accepts(acceptance.bundlePlacing, {converging: relatedBefore}, {converging: relatedAfter})
  })
}

/** Where a route through a corridor from the same port as `segment` first runs across: the jog its trunk keeps. */
function anchorOf(ctx: RoutingContext, all: readonly Segment[], segment: Segment): number | undefined {
  const heading = (route: Segment) => (route.end ? Math.sign(ctx.across(route.end) - ctx.across(route.start)) : NaN)
  const corridor = all.find(
    other => other !== segment && !other.band && samePort(other.start, segment.start) && heading(other) === heading(segment),
  )
  return corridor?.route ? ctx.crossRuns(corridor.route)[0]?.along : undefined
}
