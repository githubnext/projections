// The boundaries round cards as the layout's routes keep to them: outlines a route crosses only to leave its source's
// boundaries or enter its target's, square to them, away from their corners and never running along them, and headings
// it never crosses (see `respectsBoundaries`). A route that doesn't is drawn on the grid of cards and boundaries.
import {arrowHeadReach} from '../../arrowhead.js'
import type {ArrowBox, Point} from '../../edge-arrows.js'
import {boundaryGutter, holding, respectsBoundaries, type ArrowBoundary} from '../../edge-arrows/boundaries.js'
import {boundaryGaps} from '../../edge-arrows/gaps.js'
import {routeAroundCards} from '../../edge-arrows/grid.js'
import {orthogonalSpline} from '../../routes/orthogonal.js'
import {sampleSpline, type Spline} from '../../splines.js'
import {
  boundaryHeadingHeight,
  boundaryHeadingInset,
  boundaryHeadingTop,
  entryInset,
  routeBoundarySampleSpacing,
} from '../../edge-arrows/constants.js'
import {crossesSquare} from './square-crossings.js'
import {hubPortSpacing, positionTolerance} from '../../constants.js'
import type {LayoutEdge, LayoutNode} from '../model.js'
import {routingWork} from '../routing-work.js'
import type {Segment} from './segment.js'

/** The boundaries a layout's routes keep to: each by ID, as a top-left box with its heading's box. */
export type RouteBoundaries = ReadonlyMap<string, ArrowBoundary>

/**
 * Each boundary of a layout (`groups`, by ID, centred at `points` and sized by `sizes`) as routes see it: its outline,
 * and its heading's box where `GroupNode` draws it, set in `boundaryHeadingInset` from its left, `boundaryHeadingTop`
 * down from its top, as wide as its node's `heading` (whole: `GroupNode` draws a heading whole, past the outline if it
 * is wider). A boundary whose node gives no heading width has none: routes keep only to its outline.
 */
export function layoutBoundaries(
  groups: ReadonlyMap<string, readonly string[]>,
  points: ReadonlyMap<string, Point>,
  sizes: ReadonlyMap<string, {width: number; height: number}>,
  nodes: readonly LayoutNode[],
): RouteBoundaries {
  const byId = new Map(nodes.map(node => [node.id, node]))
  const result = new Map<string, ArrowBoundary>()
  for (const id of groups.keys()) {
    const point = points.get(id),
      size = sizes.get(id)
    if (!point || !size) continue
    const x = point.x - size.width / 2,
      y = point.y - size.height / 2
    // `headingWidth` holds the heading between the boundary's insets; the heading itself starts after the first.
    const needed = byId.get(id)?.headingWidth
    const width = needed === undefined ? undefined : Math.max(0, needed - 2 * boundaryHeadingInset)
    result.set(id, {
      x,
      y,
      width: size.width,
      height: size.height,
      ...(width !== undefined && width > 0
        ? {heading: {x: x + boundaryHeadingInset, y: y + boundaryHeadingTop, width, height: boundaryHeadingHeight}}
        : {}),
    })
  }
  return result
}

/** A route's own boundaries: those holding either of its relationship's ends, and either end that is a boundary itself. */
export function ownBoundaries(boundaries: RouteBoundaries, ends: readonly ArrowBox[], endIds: readonly string[]): Set<ArrowBoundary> {
  const list = [...boundaries.values()]
  const own = new Set<ArrowBoundary>()
  for (const end of ends) for (const boundary of holding(list, end)) own.add(boundary)
  for (const id of endIds) {
    const boundary = boundaries.get(id)
    if (boundary) own.add(boundary)
  }
  return own
}

/**
 * Whether a route keeps to the boundaries (see `respectsBoundaries`), its own being `own`, and crosses each outline
 * square to it (`crossesSquare`).
 */
export function keepsTo(route: Spline, boundaries: readonly ArrowBoundary[], own: ReadonlySet<ArrowBoundary>): boolean {
  const samples = sampleSpline(route, routeBoundarySampleSpacing)
  return respectsBoundaries(samples, boundaries, own) && boundaries.every(boundary => crossesSquare(samples, boundary))
}

/**
 * A route from `start` to `end` round `cards` that keeps to `boundaries`, leaving along `leaving` and arriving into the
 * face at `end` that looks out along `facing`: the cheapest course on the grid the cards' and boundaries' edges make
 * (see `routeAroundCards`), down the middle of the gaps between boundaries where it can, drawn as every route is
 * (`orthogonalSpline`) and ending with the arrowhead's lead-in when `lead`; `offset` across from each gap's middle, where
 * it must keep off another route there. Undefined when no course keeps to them.
 */
export function boundaryRoute(
  start: Point,
  end: Point,
  {leaving, facing}: {leaving: Point; facing: Point},
  cards: ArrowBox[],
  boundaries: readonly ArrowBoundary[],
  own: ReadonlySet<ArrowBoundary>,
  lead: boolean,
  offset = 0,
): Spline | undefined {
  const gaps = boundaryGaps(boundaries)
  const centring = {gaps, lanes: new Map(offset ? gaps.map(gap => [gap.id, offset] as const) : [])}
  const course =
    routeAroundCards(start, end, leaving, facing, cards, boundaries, own, centring) ??
    routeAroundCards(start, end, leaving, facing, cards, boundaries, own)
  const route = course && orthogonalSpline(course, {lead: lead ? arrowHeadReach : 0})
  return route && keepsTo(route, boundaries, own) ? route : undefined
}

/** The unit direction from `a` to `b`, or undefined where they meet. */
function unit(a: Point, b: Point): Point | undefined {
  const length = Math.hypot(b.x - a.x, b.y - a.y)
  return length > positionTolerance ? {x: (b.x - a.x) / length, y: (b.y - a.y) / length} : undefined
}

/** Where a layout placed its cards and boundaries, by centre and size, as `keepBackRoutes` reads it. */
export interface Placed {
  points: ReadonlyMap<string, Point>
  sizes: ReadonlyMap<string, {width: number; height: number}>
  groups: ReadonlyMap<string, readonly string[]>
  /** The cards inside blocks, which routes meet at their block. */
  blockOf: ReadonlyMap<string, string>
  laidBlocks: ReadonlyMap<string, {x: number; y: number; width: number; height: number}>
}

/** A box by its centre, as a box by its top-left corner. */
const cornered = ({x, y, width, height}: {x: number; y: number; width: number; height: number}): ArrowBox => ({
  x: x - width / 2,
  y: y - height / 2,
  width,
  height,
})

/**
 * Back edges (`back`), routed apart from the rest round the layers, redrawn where they don't keep to the boundaries:
 * from the same ports, leaving and arriving the same ways, round the cards and boundaries on their grid (see
 * `boundaryRoute`).
 */
export function keepBackRoutes(
  routes: Map<string, Spline>,
  back: readonly {id: string; from: string; to: string}[],
  boundaries: RouteBoundaries,
  {points, sizes, groups, blockOf, laidBlocks}: Placed,
): void {
  const list = [...boundaries.values()]
  if (!list.length || !back.length) return
  const boxes = new Map<string, ArrowBox>()
  for (const [id, point] of points) {
    const size = sizes.get(id)
    if (size) boxes.set(id, cornered({...point, ...size}))
  }
  const cards = [...boxes].filter(([id]) => !groups.has(id) && !blockOf.has(id)).map(([, box]) => box)
  for (const block of laidBlocks.values()) cards.push(cornered(block))
  for (const edge of back) {
    const route = routes.get(edge.id)
    const [start] = route ?? [],
      end = route?.at(-1)
    if (!route || !start || !end || start === end) continue
    const own = ownBoundaries(
      boundaries,
      [edge.from, edge.to].flatMap(id => boxes.get(id) ?? []),
      [edge.from, edge.to],
    )
    if (keepsTo(route, list, own)) continue
    const leaving = unit(start, route.find(point => unit(start, point)) ?? end)
    const arriving = unit(route.findLast(point => unit(point, end)) ?? start, end)
    if (!leaving || !arriving) continue
    const redrawn = boundaryRoute(start, end, {leaving, facing: {x: -arriving.x, y: -arriving.y}}, cards, list, own, true)
    if (redrawn) routes.set(edge.id, redrawn)
  }
}

/** The parts of the stretch from `low` to `high` that the stretch from `left` to `right` leaves clear. */
function clearOf([low, high]: readonly [number, number], left: number, right: number): [number, number][] {
  if (right <= low || left >= high) return [[low, high]]
  const parts: [number, number][] = []
  if (left > low) parts.push([low, left])
  if (right < high) parts.push([right, high])
  return parts
}

/**
 * The stretch of a card's in face (from `low` to `high` across the layers, top to bottom only) that `count` routes may
 * enter by without crossing a heading above it: the face less the headings that stand over it of the boundaries
 * holding the card that some route into it comes from outside (`entersFrom`: a route from inside a boundary, below its
 * heading, never passes it), and the room `keepsTo` keeps beside them, the widest part left. The whole face when no
 * such heading stands over it, or the part left can't hold `count` ports `hubPortSpacing` apart, `entryInset` from its
 * ends.
 */
export function enterable(
  card: ArrowBox,
  boundaries: readonly ArrowBoundary[],
  low: number,
  high: number,
  count: number,
  entersFrom: (boundary: ArrowBoundary) => boolean = () => true,
): readonly [number, number] {
  let parts: [number, number][] = [[low, high]]
  const beside = boundaryGutter / 2 + 1
  for (const boundary of holding(boundaries, card)) {
    const {heading} = boundary
    if (!heading || heading.y + heading.height > card.y || !entersFrom(boundary)) continue
    parts = parts.flatMap(part => clearOf(part, heading.x - beside, heading.x + heading.width + beside))
  }
  const widest = parts.reduce<[number, number] | undefined>(
    (best, part) => (!best || part[1] - part[0] > best[1] - best[0] ? part : best),
    undefined,
  )
  const needs = Math.max(0, count - 1) * hubPortSpacing + 2 * entryInset
  return widest && widest[1] - widest[0] >= needs ? widest : [low, high]
}

/** What routing knows of the boundaries round its cards: see `RoutingGeometry.boundaries` and the functions after it. */
export interface RoutingBoundaries {
  readonly boundaries: readonly ArrowBoundary[]
  readonly ownOf: (segment: Segment) => ReadonlySet<ArrowBoundary>
  readonly keeps: (segment: Segment, route: Spline) => boolean
  readonly gridRoute: (segment: Segment, offset: number, start: Point) => Spline | undefined
}

/**
 * The boundaries of a routing input (`input.boundaries`), and what routing asks of them: each segment's own (those
 * holding its relationship's ends, by its ELK edge in `input.parts`), whether a route keeps to them, and a segment's
 * route round `cards` and them on their grid, leaving along `axis` (see `boundaryRoute`), found once for each segment's
 * ends, lead and offset (the grid never changes while routing).
 */
export function routeBoundaries(
  input: {
    readonly boundaries?: RouteBoundaries
    readonly edges: readonly Readonly<LayoutEdge>[]
    readonly parts: ReadonlyMap<string, readonly string[]>
    readonly boxes: ReadonlyMap<string, unknown>
  },
  cornerBox: (id: string) => ArrowBox,
  axis: Point,
  cards: ArrowBox[],
): RoutingBoundaries {
  const byId = input.boundaries ?? new Map<string, ArrowBoundary>()
  const boundaries = Object.freeze([...byId.values()])
  const owns = new Map<string, ReadonlySet<ArrowBoundary>>()
  if (boundaries.length) {
    for (const edge of input.edges) {
      const ends = [edge.from, edge.to].filter(id => input.boxes.has(id))
      const own = ownBoundaries(byId, ends.map(cornerBox), [edge.from, edge.to])
      // A stretch shared by several relationships (through a shared-prerequisite junction) is each one's: it may run
      // inside any boundary that holds one of their ends.
      for (const key of input.parts.get(edge.id) ?? []) owns.set(key, new Set([...(owns.get(key) ?? []), ...own]))
    }
  }
  const none: ReadonlySet<ArrowBoundary> = new Set()
  const ownOf = (segment: Segment) => owns.get(segment.key) ?? none
  const keeps = (segment: Segment, route: Spline) => !boundaries.length || keepsTo(route, boundaries, ownOf(segment))
  const found = new Map<string, Spline | undefined>()
  const gridRoute = (segment: Segment, offset: number, start: Point) => {
    const {end} = segment
    if (!end || !boundaries.length) return undefined
    const key = `${start.x},${start.y},${end.x},${end.y},${segment.lead},${segment.key},${offset}`
    if (found.has(key)) return found.get(key)
    routingWork.boundaryRoutes++
    const route = boundaryRoute(
      start,
      end,
      {leaving: axis, facing: {x: -axis.x, y: -axis.y}},
      cards,
      boundaries,
      ownOf(segment),
      segment.lead,
      offset,
    )
    found.set(key, route)
    return route
  }
  return {boundaries, ownOf, keeps, gridRoute}
}
