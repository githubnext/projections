// What routing works with: its geometry (the cards and their faces along the axis), built once and never changed, and
// its state (each route's segments, the corridors found, crowding and the budget), which the passes change.
import type {ArrowBox, Point} from '../../edge-arrows.js'
import type {ArrowBoundary} from '../../edge-arrows/boundaries.js'
import {polylinesCross} from '../../routes/crossings.js'
import {crossingMeter, type CrossingMeter} from '../../routes/crossing-work.js'
import {crossingSampleSpacing, positionTolerance, routePolishSamples, sharedEndRadius} from '../../constants.js'
import {sampleSpline, type Spline} from '../../splines.js'
import type {LayoutEdge} from '../model.js'
import {straightRuns} from '../geometry.js'
import {leaveByBundle} from './departures.js'
import {clearance, routeClearance} from './clearance.js'
import {routeBoundaries, type RouteBoundaries} from './boundaries.js'
import {replan, Segment} from './segment.js'

export {replan, Segment, type DrawnRoute, type RoutePlan} from './segment.js'

export interface RouteBox {
  /** Centre. */
  readonly x: number
  readonly y: number
  readonly width: number
  readonly height: number
}

export interface RoutingInput {
  readonly edges: readonly Readonly<LayoutEdge>[]
  /** ELK edges of each relationship: one, or two through a junction. */
  readonly parts: ReadonlyMap<string, readonly string[]>
  /** Each ELK edge's endpoints: card IDs, or junction IDs (`j…`). */
  readonly ends: ReadonlyMap<string, {readonly from: string; readonly to: string}>
  readonly polylines: ReadonlyMap<string, readonly Readonly<Point>[]>
  readonly boxes: ReadonlyMap<string, RouteBox>
  readonly cards: ReadonlySet<string>
  /** Sibling blocks among `cards` (see `GraphLayout.blocks`): routes enter one across from their sources. */
  readonly blocks?: ReadonlySet<string>
  /** Cards with no relationships, placed in room the others leave: routes keep clear of them, but never run between them and the others. */
  readonly loose?: ReadonlySet<string>
  readonly direction: 'DOWN' | 'RIGHT'
  readonly gap: number
  /** Whether the cards are on a grid of columns, so `polylines` go around every card (see `snapToGrid`). */
  readonly grid?: boolean
  /** The boundaries round cards, by ID (see `layoutBoundaries`): routes keep to them. */
  readonly boundaries?: RouteBoundaries
}

export {routeClearance}

/**
 * What routing knows of the cards, built once from its input and never changed (frozen): the axis and distances along
 * and across it, each card's box, faces and port, the cards near a place, whether a route keeps clear of them, and a
 * route's runs (a pure function of it, kept while it lives).
 */
export interface RoutingGeometry {
  readonly input: RoutingInput
  readonly cards: ReadonlySet<string>
  readonly axis: Readonly<Point>
  /** Distance along the axis (across the layers). */
  readonly along: (point: Point) => number
  /** Distance across the axis (along the layers). */
  readonly across: (point: Point) => number
  readonly at: (alongValue: number, acrossValue: number) => Point
  readonly box: (id: string) => RouteBox
  /** A card's extent along the axis. */
  readonly depth: (id: string) => number
  /** A card's extent across the axis. */
  readonly breadth: (id: string) => number
  /** The middle of a card's out face. */
  readonly outPort: (id: string) => Point
  /** Where a card's in face is along the axis. */
  readonly inFace: (id: string) => number
  /** Each route's straight runs across the layers. */
  readonly crossRuns: (route: Spline) => readonly CrossRun[]
  /** Whether a route keeps `routeClearance` from every card but its own. */
  readonly clear: (route: Spline, own: readonly string[]) => boolean
  /** The cards whose clearance boxes may meet a rectangle (left, right, top, bottom): every one that does, and a few more. */
  readonly cardsNear: (left: number, right: number, top: number, bottom: number) => Set<string>
  /** Where the next layer of cards begins after a card: the nearest card face beyond its out face. */
  readonly firstGap: (id: string) => number
  /** The far face of the last layer of cards before a card: where the gap above its in face begins. */
  readonly previousLayer: (id: string) => number
  /** The boundaries round cards, as top-left boxes with their headings: routes keep to them (see `keeps`). */
  readonly boundaries: readonly ArrowBoundary[]
  /** The boundaries a segment's route may run inside: those holding its relationship's ends. */
  readonly ownOf: (segment: Segment) => ReadonlySet<ArrowBoundary>
  /** Whether a segment's route keeps to the boundaries round cards (see `respectsBoundaries`): always, with none. */
  readonly keeps: (segment: Segment, route: Spline) => boolean
  /** A card's box by its top-left corner, as the grid routes round it. */
  readonly cornerBox: (id: string) => ArrowBox
  /**
   * A segment's route from `start` round the cards and boundaries on their grid, `offset` across from the middles of
   * the gaps between them (see `boundaryRoute`): undefined where none keeps to them. A pure function of the geometry,
   * found once for each segment's ends, lead and offset.
   */
  readonly gridRoute: (segment: Segment, offset: number, start: Point) => Spline | undefined
}

/** A straight run of a route across the layers: where it is along the axis, and its span across it. */
export interface CrossRun {
  readonly along: number
  readonly low: number
  readonly high: number
}

/**
 * What routing changes as it goes: the segments (their plans and drawn routes; the lists themselves never change), the
 * corridor routes found, crowding, the crossing work it has done (its meter) and the polish budget of the pass running
 * now.
 */
export interface RoutingState {
  /** Each relationship's segments. */
  readonly segments: ReadonlyMap<string, readonly Segment[]>
  /** Segments into each card. */
  readonly incoming: ReadonlyMap<string, readonly Segment[]>
  /** Every segment. */
  readonly all: () => readonly Segment[]
  /** The segments that share an end with a segment (its own included): those into its target and out of its source. */
  readonly sharingAnEnd: (segment: Segment) => readonly Segment[]
  /** Corridor routes found, by segment, and the ports they were found for (see `corridorRoute`). */
  readonly corridors: Map<Segment, {memo: string; route: Spline | undefined}>
  /** Whether two routes cross, away from `ignore`, testing only routes whose bounds touch: work counted on `meter`. */
  readonly quickCross: (a: Spline, b: Spline, ignore: readonly Point[], radius: number) => boolean
  /** How many routes sharing an end with `segment` its route crosses: of those `counted` keeps, when given. */
  readonly crossingsOf: (segment: Segment, counted?: (other: Segment) => boolean) => number
  /** How much wider the layer gap must grow for parallel runs to keep full turns. */
  crowding: number
  /** The crossing work this run has done: its budgets read it (see `CrossingMeter`). */
  readonly meter: CrossingMeter
  /**
   * The polish budget of the pass running now: from the meter's `walked` at `from`, `samples` more (see
   * `passPolishSamples`). The pipeline gives each pass its own; outside it, routing has every pass's together
   * (`routePolishSamples`).
   */
  budget: PolishBudget
  /**
   * Whether this pass may still polish its routes (corridors, track orders, untangling, trunk swaps, unhiding): until
   * it has spent its budget (`budget`) testing routes for crossings.
   */
  readonly polishing: () => boolean
}

/** Crossing work a pass may spend: from its run's meter's `walked` at `from`, `samples` more. */
export interface PolishBudget {
  readonly from: number
  readonly samples: number
}

/** Routing's geometry and its state together, as the functions inside a pass see them: only `state` changes. */
export interface RoutingContext extends RoutingGeometry {
  readonly state: RoutingState
}

/** A pass's view of routing: its geometry, and the state it changes. */
export function routing(geometry: RoutingGeometry, state: RoutingState): RoutingContext {
  return {...geometry, state}
}

/** Routing's geometry and a new state for `input`, together (see `routingGeometry` and `routingState`). */
export function routingContext(input: RoutingInput): RoutingContext {
  const geometry = routingGeometry(input)
  return routing(geometry, routingState(geometry))
}

/**
 * Routing's geometry for `input`, frozen: readonly throughout, and at run time the geometry, its input and every card's
 * box (a frozen copy, taken once, so the cached clearances and layers always match the boxes routes are drawn against).
 */
export function routingGeometry(given: RoutingInput): RoutingGeometry {
  const boxes = new Map([...given.boxes].map(([id, box]) => [id, Object.freeze({...box})]))
  const input: RoutingInput = Object.freeze({...given, boxes})
  const {cards, direction} = input
  const axis = Object.freeze(direction === 'DOWN' ? {x: 0, y: 1} : {x: 1, y: 0})
  const along = (point: Point) => point.x * axis.x + point.y * axis.y
  const across = (point: Point) => point.x * axis.y + point.y * axis.x
  const at = (alongValue: number, acrossValue: number): Point =>
    direction === 'DOWN' ? {x: acrossValue, y: alongValue} : {x: alongValue, y: acrossValue}
  const box = (id: string) => boxes.get(id)!
  const depth = (id: string) => (direction === 'DOWN' ? box(id).height : box(id).width)
  const breadth = (id: string) => (direction === 'DOWN' ? box(id).width : box(id).height)
  const outPort = (id: string) => at(along(box(id)) + depth(id) / 2, across(box(id)))
  const inFace = (id: string) => along(box(id)) - depth(id) / 2

  // Each route's straight runs across the layers, kept while the route is unchanged.
  const crossRunsOf = new WeakMap<Spline, CrossRun[]>()
  const crossRuns = (route: Spline) => {
    let value = crossRunsOf.get(route)
    if (!value) {
      value = straightRuns(route)
        .filter(run => Math.abs(along(run.to) - along(run.from)) < positionTolerance)
        .map(run => ({
          along: along(run.from),
          low: Math.min(across(run.from), across(run.to)),
          high: Math.max(across(run.from), across(run.to)),
        }))
      crossRunsOf.set(route, value)
    }
    return value
  }
  const {clear, cardsNear} = clearance(cards, box)
  // The ends each card's segments lead to (cards, or junctions): those of the relationships routed, part by part.
  const leadsTo = new Map<string, string[]>()
  for (const edge of input.edges) {
    for (const key of input.parts.get(edge.id) ?? []) {
      const ends = input.ends.get(key)
      if (ends) leadsTo.set(ends.from, [...(leadsTo.get(ends.from) ?? []), ends.to])
    }
  }
  const nextLayer = new Map<string, number>()
  // Across the layers, what a card's routes span: from its own breadth to each of their targets' whole breadth, where
  // their ports may lie (see `assign`).
  const reach = (id: string) => {
    const centre = across(box(id))
    let [low, high] = [centre - breadth(id) / 2, centre + breadth(id) / 2]
    for (const to of leadsTo.get(id) ?? []) {
      const target = across(box(to))
      ;[low, high] = [Math.min(low, target - breadth(to) / 2), Math.max(high, target + breadth(to) / 2)]
    }
    return [low - routeClearance, high + routeClearance] as const
  }
  const firstGap = (id: string) => {
    let value = nextLayer.get(id)
    if (value === undefined) {
      const face = along(box(id)) + depth(id) / 2
      // Only cards across from the card's routes end the gap: in a boundary laid out on its own, a card beside it in
      // another boundary, nowhere near its routes, starts at a place of its own.
      const [low, high] = reach(id)
      value = Infinity
      for (const other of cards) {
        const near = along(box(other)) - depth(other) / 2
        const side = across(box(other))
        if (side + breadth(other) / 2 < low || side - breadth(other) / 2 > high) continue
        if (other !== id && near > face + 1) value = Math.min(value, near)
      }
      nextLayer.set(id, value)
    }
    return value
  }
  const previousLayer = (id: string) => {
    const face = inFace(id)
    let value = -Infinity
    for (const other of cards) {
      const far = along(box(other)) + depth(other) / 2
      if (other !== id && far < face - 1) value = Math.max(value, far)
    }
    return value
  }
  const cornerBox = (id: string): ArrowBox => {
    const {x, y, width, height} = box(id)
    return {x: x - width / 2, y: y - height / 2, width, height}
  }
  const {boundaries, ownOf, keeps, gridRoute} = routeBoundaries(input, cornerBox, axis, [...cards].map(cornerBox))
  return Object.freeze({
    input,
    cards,
    axis,
    along,
    across,
    at,
    box,
    depth,
    breadth,
    outPort,
    inFace,
    crossRuns,
    clear,
    cardsNear,
    firstGap,
    previousLayer,
    boundaries,
    ownOf,
    keeps,
    cornerBox,
    gridRoute,
  })
}

/** A new routing state on `geometry`: every relationship's segments at their ports, none drawn yet. */
export function routingState(geometry: RoutingGeometry): RoutingState {
  const {input, cards, box, outPort} = geometry
  const meter = crossingMeter()
  const segments = new Map<string, Segment[]>()
  const incoming = new Map<string, Segment[]>()
  for (const edge of input.edges) {
    const keys = input.parts.get(edge.id)!
    const list = keys.map((key, index): Segment => {
      const {from, to} = input.ends.get(key)!
      return new Segment(key, from, to, index === keys.length - 1, edge.bundle, {start: outPort(from)}, edge.merge)
    })
    for (const segment of list) {
      if (!cards.has(segment.to)) replan(segment, {end: {x: box(segment.to).x, y: box(segment.to).y}})
      else incoming.set(segment.to, [...(incoming.get(segment.to) ?? []), segment])
    }
    segments.set(edge.id, list)
  }
  // The segments never change once made, only their plans and routes: one list, and each card's segments by end.
  const every = [...segments.values()].flat()
  const all = () => every
  const leaving = new Map<string, Segment[]>(),
    arriving = new Map<string, Segment[]>()
  for (const segment of every) {
    leaving.set(segment.from, [...(leaving.get(segment.from) ?? []), segment])
    arriving.set(segment.to, [...(arriving.get(segment.to) ?? []), segment])
  }
  const sharingAnEnd = (segment: Segment) => [
    ...(arriving.get(segment.to) ?? []),
    ...(leaving.get(segment.from) ?? []).filter(other => other.to !== segment.to),
  ]
  leaveByBundle(every, cards, geometry)
  const leavers = new Map<string, number>()
  for (const segment of every) leavers.set(segment.from, (leavers.get(segment.from) ?? 0) + 1)
  for (const segment of every) {
    if (cards.has(segment.from) && cards.has(segment.to) && leavers.get(segment.from) === 1) replan(segment, {slides: true})
  }
  // Each route's samples and bounds, kept while the route is unchanged: crossing tests skip routes that can't touch.
  const sampledRoutes = new WeakMap<Spline, {points: Point[]; box: readonly [number, number, number, number]}>()
  const sampled = (route: Spline) => {
    let value = sampledRoutes.get(route)
    if (!value) {
      const points = sampleSpline(route, crossingSampleSpacing)
      const xs = points.map(point => point.x),
        ys = points.map(point => point.y)
      value = {points, box: [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)]}
      sampledRoutes.set(route, value)
    }
    return value
  }
  const quickCross = (a: Spline, b: Spline, ignore: readonly Point[], radius: number) => {
    const p = sampled(a),
      q = sampled(b)
    if (p.box[1] < q.box[0] || q.box[1] < p.box[0] || p.box[3] < q.box[2] || q.box[3] < p.box[2]) return false
    return polylinesCross(p.points, q.points, ignore, radius, meter)
  }
  const crossingsOf = (segment: Segment, counted?: (other: Segment) => boolean) =>
    sharingAnEnd(segment).filter(
      other =>
        other !== segment &&
        other.route &&
        (!counted || counted(other)) &&
        quickCross(
          segment.route!,
          other.route,
          [segment.end!, other.end!, ...(other.from === segment.from ? [segment.start] : [])],
          other.from === segment.from ? sharedEndRadius.sameSource : sharedEndRadius.other,
        ),
    ).length
  const state: RoutingState = {
    segments,
    incoming,
    all,
    sharingAnEnd,
    corridors: new Map(),
    quickCross,
    crossingsOf,
    crowding: 0,
    meter,
    budget: {from: 0, samples: routePolishSamples},
    polishing: () => meter.walked - state.budget.from < state.budget.samples,
  }
  return state
}
