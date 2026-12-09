// Gap centring among routes drawn together: lanes spread evenly about a gap's centre line for runs that share it.
import {trackSpacing} from '../routes/tracks.js'
import {boundaryGutter, minimumLaneSpacing} from './constants.js'
import {gapCentre, type BoundaryGap, type GapRun, type GapRunEnd} from './gaps.js'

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

/** Lane offsets clear of the `taken` lines at one spacing: the half-spacing steps nearest the centre, in the room. */
function clearOffsets(count: number, taken: readonly number[], room: number, spacing: number): number[] {
  const half = spacing / 2
  const reach = Math.floor(room / 2 / half)
  const candidates = Array.from({length: 2 * reach + 1}, (_, index) => (index - reach) * half).toSorted(
    (a, b) => Math.abs(a) - Math.abs(b) || a - b,
  )
  const chosen: number[] = []
  for (const offset of candidates) {
    if (chosen.length === count) break
    if ([...taken, ...chosen].every(line => Math.abs(line - offset) >= spacing)) chosen.push(offset)
  }
  return chosen.toSorted((a, b) => a - b)
}

/**
 * `count` lane offsets from a gap's centre line, in order across, `spacing` apart (or closer where the `room` between
 * its gutters is narrower): spread evenly about the centre where no shaft is `taken`; otherwise on the half-spacing
 * steps nearest the centre that keep the spacing from every taken line, the spacing halved until they all fit, down to
 * `minimumLaneSpacing`. Where even that can't fit them, they are spread evenly over the room, taken lines or not.
 */
export function laneOffsets(count: number, taken: readonly number[], room: number, spacing: number): number[] {
  const even = () => {
    const step = count > 1 ? Math.min(spacing, room / (count - 1)) : 0
    return Array.from({length: count}, (_, position) => (position - (count - 1) / 2) * step)
  }
  if (!taken.length) return even()
  // Halved each time, the last try at exactly `minimumLaneSpacing`.
  for (let gap = spacing; ; gap = Math.max(minimumLaneSpacing, gap / 2)) {
    const offsets = clearOffsets(count, taken, room, gap)
    if (offsets.length === count) return offsets
    if (gap <= minimumLaneSpacing) return even()
  }
}

/**
 * Lanes (`BoxEdgeOptions.gapLanes`) for routes drawn together, so no two runs through one gap lie on one another:
 * routes whose runs overlap along a gap (chained, and each route once however many runs it has there, since it takes
 * one lane per gap) are spread evenly about its centre line, `spacing` apart, or closer where the gap
 * between its gutters is narrower than that, in the order across in which their legs in and out cross each other's
 * runs least (each placed where it adds fewest crossings; earlier routes first where it's even). One map per route
 * (`BoxEdge.gaps` of each), from gap id to the lane's offset from the centre line; a run that shares its gap with
 * none keeps the centre line. A port-fixed straight shaft (`GapRun.fixed`) keeps its own line and gets no lane; the
 * others are placed clear of it (`laneOffsets`).
 */
export function gapLanes(
  routes: readonly (readonly GapRun[] | undefined)[],
  gaps: readonly BoundaryGap[],
  spacing = trackSpacing,
): Map<string, number>[] {
  const lanes = routes.map(() => new Map<string, number>())
  for (const gap of gaps) {
    // Each route's runs through this gap; routes are joined when any of their runs overlap along it, so a route keeps
    // one lane however many groups its runs fall in.
    const through = routes.flatMap((route, index) => {
      const runs = (route ?? []).filter(run => run.gap === gap.id)
      return runs.length ? [{index, runs}] : []
    })
    const overlap = (p: GapRun, q: GapRun) => Math.min(p.to, q.to) > Math.max(p.from, q.from)
    const up = through.map((_, at) => at)
    const root = (at: number): number => (up[at] === at ? at : (up[at] = root(up[at] ?? at)))
    for (const [at, p] of through.entries()) {
      for (const [later, q] of through.entries()) {
        if (later > at && p.runs.some(run => q.runs.some(other => overlap(run, other)))) up[root(later)] = root(at)
      }
    }
    const groups = new Map<number, typeof through>()
    for (const [at, item] of through.entries()) groups.set(root(at), [...(groups.get(root(at)) ?? []), item])
    const room = gap.high - gap.low - 2 * boundaryGutter
    for (const members of groups.values()) {
      if (members.length < 2) continue
      // Port-fixed shafts keep their lines; the other routes take lanes clear of them.
      const fixed = members.filter(member => member.runs.some(run => run.fixed === true))
      const movable = members.filter(member => !fixed.includes(member))
      if (!movable.length) continue
      // Placed one by one, each where its runs' legs cross those already placed least.
      const crossed = (low: (typeof members)[number], high: (typeof members)[number]) =>
        low.runs.reduce((sum, run) => sum + high.runs.reduce((count, other) => count + crossings(run, other), 0), 0)
      const order: typeof members = []
      for (const member of movable) {
        const cost = (position: number) =>
          order.reduce((sum, other, at) => sum + (at < position ? crossed(other, member) : crossed(member, other)), 0)
        let best = order.length
        for (let position = order.length - 1; position >= 0; position--) if (cost(position) < cost(best)) best = position
        order.splice(best, 0, member)
      }
      const offsets = laneOffsets(
        order.length,
        fixed.flatMap(member => member.runs.map(run => run.at - gapCentre(gap))),
        room,
        spacing,
      )
      for (const [position, {index}] of order.entries()) lanes[index]?.set(gap.id, offsets[position] ?? 0)
    }
  }
  return lanes
}
