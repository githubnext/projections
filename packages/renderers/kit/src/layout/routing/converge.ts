// Routes converging on one card never cross: they turn early or late, swap trunks, take another way, or swap ports.
import {convergeRadius, convergeSharedSourceRadius, staggerBudget, staggerLimit} from '../../constants.js'
import {routeRadius} from '../../routes/s-bend.js'
import {routeCrossings, routesCross} from '../../routes/crossings.js'
import {trackSpacing} from '../../routes/tracks.js'
import type {Point} from '../../edge-arrows.js'
import {routing, type RoutingContext, type RoutingGeometry, type RoutingState, type Segment} from './context.js'
import {replan} from './segment.js'
import {build} from './build.js'
import {trial} from './trial.js'
import {keepsPort} from './kept-ports.js'
import {acceptance, accepts} from './objective.js'
import {assign, byLeaving} from './ports.js'
import {swapTrunks} from './trunk-swaps.js'

export function untangleConverging(geometry: RoutingGeometry, state: RoutingState): RoutingState {
  const ctx = routing(geometry, state)
  for (const [target, list] of ctx.state.incoming) {
    if (!ctx.state.polishing()) return state
    if (list.length < 2) continue
    // Ports in the order the routes come from (where they leave their sources), as `assign` placed them first.
    const ordered = byLeaving(ctx, list)
    // Each stagger rebuilds routes and recounts their crossings: a hub's budget grows with its routes, so a card many
    // routes converge on (where untangling one pair can tangle another) can't take the whole layout's time.
    let staggers = Math.min(staggerBudget * list.length, staggerLimit)
    // Routes converging on one card never cross: swap neighbouring ports until none do.
    for (let round = 0; round < ordered.length * 2; round++) {
      let changed = false
      for (let i = 0; i < ordered.length; i++) {
        // Once the staggers are spent, only neighbouring ports can change places: farther pairs need no test.
        for (let j = i + 1; j < (staggers > 0 ? ordered.length : Math.min(ordered.length, i + 2)); j++) {
          if (!ctx.state.polishing()) return state
          const [a, b] = [ordered[i], ordered[j]]
          if (!a || !b || !crosses(ctx, a, b)) continue
          // Keep the order they come from: turn one before the other, or route one another way.
          if (staggers > 0 && (staggers--, stagger(ctx, a, b))) {
            changed = true
            continue
          }
          // Only if nothing else helps do neighbouring ports change places: kept where the pair then crosses less often.
          if (j === i + 1) {
            const was = crossings(ctx, a, b)
            ordered[i] = b
            ordered[j] = a
            assign(ctx, target, ordered)
            if (accepts(acceptance.portSwap, {converging: was}, {converging: () => crossings(ctx, b, a)})) {
              changed = true
              continue
            }
            ordered[i] = a
            ordered[j] = b
            assign(ctx, target, ordered)
          }
        }
      }
      if (!changed) break
    }
  }
  return state
}

/** The points two routes into one card may meet at without crossing: their ports, and a source they share. */
const ignored = (a: Segment, b: Segment): Point[] =>
  [a.end, b.end, ...(a.from === b.from ? [a.start] : [])].filter((point): point is Point => point !== undefined)

/** How near their shared points two routes may pass without crossing there: farther for two from one source. */
const radius = (a: Segment, b: Segment): number => (a.from === b.from ? convergeSharedSourceRadius : convergeRadius)

function crosses(ctx: RoutingContext, a: Segment, b: Segment): boolean {
  return !!a.route && !!b.route && routesCross(a.route, b.route, ignored(a, b), radius(a, b), ctx.state.meter)
}

/** How often two routes into one card cross. */
function crossings(ctx: RoutingContext, a: Segment, b: Segment): number {
  return a.route && b.route ? routeCrossings(a.route, b.route, ignored(a, b), radius(a, b), ctx.state.meter).length : 0
}

/** One route's turns moved early or late in its band, keeping the widest turns the band allows, then tighter ones. */
function stagger(ctx: RoutingContext, a: Segment, b: Segment): boolean {
  // A move that untangles the pair but crosses another route sharing an end with either is no move.
  const others = () => ctx.state.crossingsOf(a) + ctx.state.crossingsOf(b) - 2 * Number(crosses(ctx, a, b))
  const before = {converging: others()}
  // Ports given up (see `keepsPort`): each hides a line.
  const portsLost = () => [a, b].filter(segment => !keepsPort(ctx, segment)).length
  const fixed = () =>
    accepts(acceptance.untangled, undefined, {converging: () => Number(crosses(ctx, a, b))}) &&
    accepts(acceptance.stagger, before, {converging: others, hidden: portsLost})
  for (const segment of [a, b]) if (shift(ctx, segment, segment === a ? b : a, fixed)) return true
  // Or their trunks change places, so the routes leaving each port the same way still turn together.
  if (a.band && b.band && swapTrunks(ctx, a, b) && fixed()) return true
  // Or one gives up turning with its card's trunk, for a later gap; or, last, follows ELK's course around the cards.
  for (const flag of ['late', 'around'] as const) {
    for (const segment of [a, b]) {
      if (segment[flag]) continue
      const kept = trial(
        ctx,
        [segment],
        () => {
          replan(segment, flag === 'late' ? {late: true} : {around: true})
          build(ctx, segment)
        },
        // A later gap may be wider than the first: its own early or late turns may clear what its middle doesn't.
        () => fixed() || (flag === 'late' && shift(ctx, segment, segment === a ? b : a, fixed)),
      )
      if (kept) return true
    }
  }
  // Among boundaries, where a corridor beside them still crosses the other: one goes round them on their grid.
  return ctx.boundaries.length > 0 && [a, b].some(segment => roundBoundaries(ctx, segment, fixed))
}

/** `segment` routed round the cards and boundaries on their grid (`RoutePlan.grid`); whether that untangled the pair. */
function roundBoundaries(ctx: RoutingContext, segment: Segment, fixed: () => boolean): boolean {
  if (segment.grid !== undefined) return false
  return trial(
    ctx,
    [segment],
    () => {
      replan(segment, {grid: 0})
      build(ctx, segment)
    },
    () => segment.grid !== undefined && !!segment.route && segment.route === ctx.gridRoute(segment, 0, segment.start) && fixed(),
  )
}

/** `segment`'s run moved early or late in its band, keeping full turns; whether that untangled the pair (else it's put back). */
function shift(ctx: RoutingContext, segment: Segment, other: Segment, fixed: () => boolean): boolean {
  const band = segment.band
  if (!band) return false
  const [low, high] = band
  const middle = (low + high) / 2
  // Where its run is now: where it was moved, or the band's middle shifted by its track.
  const now = segment.run ?? middle + (segment.track ?? 0)
  // Early or late in its band, keeping full turns, at least a track from where it is.
  return trial(ctx, [segment], () => {
    for (const run of [Math.min(middle, low + routeRadius), Math.max(middle, high - routeRadius)]) {
      if (Math.abs(run - now) < trackSpacing) continue
      replan(segment, {run})
      build(ctx, segment)
      // Only a run it still turns on there: one the boundaries round cards turn away sends it another way, no shift.
      if (segment.band && (fixed() || recorridor(ctx, other, fixed))) return true
    }
    return false
  })
}

/**
 * A route through a corridor between cards finds its corridor again, now that the other has moved: its turns then
 * keep a track from the other's run, and clear of it.
 */
function recorridor(ctx: RoutingContext, segment: Segment, fixed: () => boolean): boolean {
  if (segment.band || segment.around || !ctx.cards.has(segment.to)) return false
  return trial(
    ctx,
    [segment],
    () => {
      ctx.state.corridors.delete(segment)
      build(ctx, segment)
    },
    fixed,
    'restore',
  )
}
