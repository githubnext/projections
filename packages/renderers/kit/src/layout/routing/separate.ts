// Separating parallel runs: routes leaving one port turn together, and runs sharing a gap take separate tracks.
import {routeRadius} from '../../routes/s-bend.js'
import {trackSpacing} from '../../routes/tracks.js'
import {routing, type RoutingContext, type RoutingGeometry, type RoutingState, type Segment} from './context.js'
import {moveRun, turnOf, type Run} from './runs.js'
import {separateBundles} from './bundles.js'
import {moveTrunksOff} from './trunk-moves.js'
import {samePort, spansOverlap, trunkKey} from './keys.js'
import {positionTolerance, runJogLeast} from '../../constants.js'

/**
 * Crossing runs that would lie on one another in a shared gap take separate tracks, in the order that crosses
 * least; runs already moved (a track, or a turn early or late) are taken where they are now.
 */
export function separateRuns(geometry: RoutingGeometry, state: RoutingState): RoutingState {
  const ctx = routing(geometry, state)
  const {along, across} = ctx
  const all = ctx.state.all()
  alignTrunks(ctx, all)
  // Crossing runs that would lie on one another in a shared gap take separate tracks, in the order that crosses least.
  const runs = new Map<Segment, Run>()
  for (const segment of all) {
    if (!segment.band) continue
    const turn = turnOf(ctx, segment)
    if (!turn || Math.abs(turn.across) < runJogLeast) continue
    runs.set(segment, {
      along: along(segment.start) + turn.middle,
      low: Math.min(across(segment.start), across(segment.end!)),
      high: Math.max(across(segment.start), across(segment.end!)),
      sign: Math.sign(turn.across),
      middle: along(segment.start) + (segment.band[0] + segment.band[1]) / 2,
    })
  }
  for (const group of overlappingClusters(ctx, runs)) separateBundles(ctx, all, runs, group)
  moveTrunksOff(ctx, all, runs)
  return state
}

/** Routes leaving one port the same way turn together, as one trunk: at the earliest of their runs. */
function alignTrunks(ctx: RoutingContext, all: readonly Segment[]): void {
  const trunks = new Map<string, Segment[]>()
  for (const segment of all) {
    if (!segment.band) continue
    const turn = turnOf(ctx, segment)
    if (!turn || Math.abs(turn.across) < runJogLeast) continue
    const id = trunkKey(segment.start, Math.sign(turn.across))
    trunks.set(id, [...(trunks.get(id) ?? []), segment])
  }
  for (const trunk of trunks.values()) {
    if (trunk.length < 2) continue
    const middleOf = (segment: Segment) => turnOf(ctx, segment)!.middle
    const earliest = Math.min(...trunk.map(middleOf))
    for (const segment of trunk) {
      if (Math.abs(middleOf(segment) - earliest) > positionTolerance && Math.abs(middleOf(segment) - earliest) < trackSpacing) {
        moveRun(ctx, segment, ctx.along(segment.start) + earliest)
      }
    }
  }
}

/** Groups of runs that lie on one another (transitively), each group with at least one run. */
function overlappingClusters(ctx: RoutingContext, runs: ReadonlyMap<Segment, Run>): Segment[][] {
  const overlapping = (a: Segment, b: Segment) => {
    const p = runs.get(a)!,
      q = runs.get(b)!
    // Routes leaving one port the same way that can turn in one place (their bands share room for a full turn) are one
    // trunk: in one group, so the group moves them as one (a group of one trunk has nothing to separate). Turning in
    // different gaps, they are not.
    if (p.sign === q.sign && samePort(a.start, b.start)) {
      const reach = (segment: Segment) => {
        const [near, far] = segment.band ?? [0, 0]
        return [ctx.along(segment.start) + near, ctx.along(segment.start) + far] as const
      }
      const [low, high] = [Math.max(reach(a)[0], reach(b)[0]), Math.min(reach(a)[1], reach(b)[1])]
      return high - low >= 2 * routeRadius
    }
    return Math.abs(p.along - q.along) < trackSpacing && spansOverlap(p, q)
  }
  const members = [...runs.keys()]
  const cluster = new Map(members.map(segment => [segment, segment]))
  const root = (segment: Segment): Segment => (cluster.get(segment) === segment ? segment : root(cluster.get(segment)!))
  for (let i = 0; i < members.length; i++) {
    for (let j = i + 1; j < members.length; j++) {
      if (overlapping(members[i]!, members[j]!)) cluster.set(root(members[i]!), root(members[j]!))
    }
  }
  const clusters = new Map<Segment, Segment[]>()
  for (const segment of members) clusters.set(root(segment), [...(clusters.get(root(segment)) ?? []), segment])
  return [...clusters.values()]
}
