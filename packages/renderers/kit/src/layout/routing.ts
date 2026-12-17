// Relationship routes between laid-out cards.
import {joinSplines, type Spline} from '../splines.js'
import type {RoutePorts} from './model.js'
import {routingGeometry, routingState, type RoutingInput} from './routing/context.js'
import {runPipeline, type Checkpoint} from './routing/pipeline.js'
import {routingWork} from './routing-work.js'

/**
 * When a try at a layer gap is certain to be laid out again, wider (see `layOutFitting`), so its routes would never be
 * used. Crowding only grows, and only while runs are separated, so routing stops at the first of these it meets.
 */
export interface Redone {
  /** Crowding at which the next try's gap is the widest, whatever the rest of routing finds. */
  widest: number
  /** Crowding above which the try is redone; it is final once runs are separated the last time. */
  above: number
  /**
   * The last try's crowding, for a try at a gap grown from it: within `above` of it, the growth relieved nothing, so
   * the try is kept rather than redone. Routing stops early only once its crowding has passed it.
   */
  last?: number
}

/** Whether a try whose crowding is final is laid out again (see `Redone`). */
export function isRedone(crowding: number, redone: Redone): boolean {
  return crowding > redone.above && !unrelieved(crowding, redone.above, redone.last)
}

/**
 * Whether a grown try's crowding is its last try's (`last`, when given), within `above`, the crowding a layout lets be:
 * growing relieved nothing.
 */
export function unrelieved(crowding: number, above: number, last: number | undefined): boolean {
  return last !== undefined && Math.abs(crowding - last) <= above
}

/** When routing stops at each checkpoint of the pipeline (`Checkpoint`), given how a try is redone. */
const stops: Readonly<Record<Checkpoint, (crowding: number, redone: Redone) => boolean>> = {
  // Crowding only grows: once it reaches the widest gap's, the next try is at that gap whatever happens next, unless it
  // may yet end where the last try's did.
  widest: (crowding, {widest, above, last}) => crowding >= widest && (last === undefined || crowding > last + above),
  // Crowding is final now: the passes after this still move runs, but only `separateRuns` raises crowding.
  final: isRedone,
}

/**
 * Every relationship's route, drawn as one S between its cards' ports
 * (`sBend`) wherever that S passes clear of every other card, and otherwise
 * along ELK's orthogonal course around them, one S per jog (`smoothRoute`).
 * A card's outgoing relationships share one port, the middle of its out face,
 * so they leave together and part as they turn. Its incoming relationships
 * get ports spread over its in face in the order they approach, so routes
 * converging on one card never cross. With `redone`, routing stops, returning
 * no routes, as soon as its crowding (see `crowding`) says the try is laid out again. The passes run in the order
 * `pipeline` lists them.
 */
export function routeEdges(
  input: RoutingInput,
  redone?: Redone,
): {routes: Map<string, Spline>; ports: Map<string, RoutePorts>; crowding: number} | {crowding: number} {
  const geometry = routingGeometry(input)
  const {state, stopped} = runPipeline(geometry, routingState(geometry), {
    stop: (checkpoint, reached) => redone !== undefined && stops[checkpoint](reached.crowding, redone),
  })
  if (stopped) {
    routingWork.stopped++
    return {crowding: state.crowding}
  }

  const routes = new Map<string, Spline>()
  const ports = new Map<string, RoutePorts>()
  for (const edge of input.edges) {
    const list = state.segments.get(edge.id)!
    const route = list.map(segment => segment.route!).reduce(joinSplines)
    if (route.some(point => !Number.isFinite(point.x) || !Number.isFinite(point.y))) {
      throw new Error(`Graph layout did not produce a route for "${edge.id}".`)
    }
    routes.set(edge.id, route)
    const source = geometry.box(edge.from),
      target = geometry.box(edge.to)
    const only = list.length === 1 ? list[0] : undefined
    ports.set(edge.id, {
      from: {x: route[0]!.x - source.x, y: route[0]!.y - source.y},
      to: {x: route.at(-1)!.x - target.x, y: route.at(-1)!.y - target.y},
      ...(only?.bend ? {bend: only.bend, ...(only.track !== undefined && only.track !== 0 ? {track: only.track} : {})} : {}),
    })
  }
  routingWork.routed++
  return {routes, ports, crowding: state.crowding}
}
