// Gap centring among routes drawn together: lanes spread evenly about a gap's centre line for runs that share it.
import {trackSpacing} from '../routes/tracks.js'
import {boundaryGutter} from './constants.js'
import type {BoundaryGap, GapRun, GapRunEnd} from './gaps.js'

/**
 * How many times two runs' legs cross, with `low` in the lane nearer the gap's low side: a leg leaving a run toward
 * the other run's side crosses it where it leaves within the other's extent along the gap.
 */
function crossings(low: GapRun, high: GapRun): number {
  const within = (end: GapRunEnd, run: GapRun) =>
    end.along > Math.min(run.ends[0].along, run.ends[1].along) && end.along < Math.max(run.ends[0].along, run.ends[1].along)
  return (
    low.ends.filter(end => end.side === 1 && within(end, high)).length + high.ends.filter(end => end.side === -1 && within(end, low)).length
  )
}

/**
 * Lanes (`BoxEdgeOptions.gapLanes`) for routes drawn together, so no two runs through one gap lie on one another:
 * runs that overlap along a gap are spread evenly about its centre line, `spacing` apart, or closer where the gap
 * between its gutters is narrower than that, in the order across in which their legs in and out cross each other's
 * runs least (each placed where it adds fewest crossings; earlier routes first where it's even). One map per route
 * (`BoxEdge.gaps` of each), from gap id to the lane's offset from the centre line; a run that shares its gap with
 * none keeps the centre line.
 */
export function gapLanes(
  routes: readonly (readonly GapRun[] | undefined)[],
  gaps: readonly BoundaryGap[],
  spacing = trackSpacing,
): Map<string, number>[] {
  const lanes = routes.map(() => new Map<string, number>())
  for (const gap of gaps) {
    const runs = routes.flatMap((route, index) => (route ?? []).filter(run => run.gap === gap.id).map(run => ({run, index})))
    // Runs that overlap along the gap, chained: each such group is spread across the gap together.
    const groups: (typeof runs)[] = []
    for (const item of runs.toSorted((p, q) => p.run.from - q.run.from)) {
      const group = groups.at(-1)
      if (group && Math.max(...group.map(other => other.run.to)) > item.run.from) group.push(item)
      else groups.push([item])
    }
    const room = gap.high - gap.low - 2 * boundaryGutter
    for (const group of groups) {
      // Each route once, by its first run in the group.
      const members = [...new Map(group.toReversed().map(item => [item.index, item.run])).entries()].toSorted(([p], [q]) => p - q)
      if (members.length < 2) continue
      const order: (typeof members)[number][] = []
      for (const member of members) {
        const cost = (position: number) =>
          order.reduce((sum, other, at) => sum + (at < position ? crossings(other[1], member[1]) : crossings(member[1], other[1])), 0)
        let best = order.length
        for (let position = order.length - 1; position >= 0; position--) if (cost(position) < cost(best)) best = position
        order.splice(best, 0, member)
      }
      const step = Math.min(spacing, room / (order.length - 1))
      for (const [position, [index]] of order.entries()) lanes[index]?.set(gap.id, (position - (order.length - 1) / 2) * step)
    }
  }
  return lanes
}
