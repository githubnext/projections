// Back edges: from a source's out face round the layers between to its target's out face, beside every card on the way.
import {arrowHeadReach} from '../arrowhead.js'
import type {Point} from '../edge-arrows.js'
import {portInset, portSpacing} from '../routes/ports.js'
import {routeRadius, routeTail} from '../routes/s-bend.js'
import {joinSplines, lineSpline, sampleSpline, type Spline} from '../splines.js'
import {compareIds, type LayoutEdge} from './model.js'
import {edgeNodeSpacing} from './placement.js'
import {cyclePorts, type Centred, type CycleRouting, type Frame, type Span} from './cycle-frame.js'

/** How far a back edge's run lies past the face it leaves: a forward route's tail stub and full turn. */
const leaveDepth = routeTail + routeRadius
/** How far a back edge's run lies past the face it enters: a full turn and its arrowhead's lead-in, as between layers. */
const enterDepth = routeRadius + arrowHeadReach + 2
/** Space between a back edge's runs or lanes and another route beside it. */
const laneSpacing = 8
/** Space a back edge's run keeps from a card it passes. */
const runClearance = 10
/** A boundary's heading band (see `boundaryPadding`), which back edges keep clear of. */
const headingBand = 52

/** What back edges keep clear of: cards and boundaries' headings, and every route's course. */
interface Obstacles {
  /** Cards, blocks and boundaries' heading bands, by ID. */
  cards: [string, Span][]
  /** Cards, blocks and whole boundaries, which lanes go beside. */
  walls: Span[]
  /** Every route's course, sampled, by route ID. */
  courses: Map<string, Point[]>
}

function obstacles(input: CycleRouting, frame: Frame): Obstacles {
  const cards: [string, Span][] = []
  const walls: Span[] = []
  for (const [id, box] of input.boxes) {
    const extent = frame.span(box)
    walls.push(extent)
    if (!input.groups.has(id)) cards.push([id, extent])
    // A boundary's heading is its top band, whichever way its layers run.
    else if (input.direction === 'DOWN') cards.push([id, {...extent, a1: Math.min(extent.a1, extent.a0 + headingBand)}])
    else cards.push([id, {...extent, c1: Math.min(extent.c1, extent.c0 + headingBand)}])
  }
  const courses = new Map<string, Point[]>()
  for (const [id, route] of input.routes) courses.set(id, sampleSpline(route, 3))
  return {cards, walls, courses}
}

/** Whether a run at `along`, across from `c0` to `c1`, keeps clear of cards (but `own`) and off every course. */
function clearRun(found: Obstacles, frame: Frame, along: number, c0: number, c1: number, own: ReadonlySet<string>): boolean {
  const [low, high] = c0 < c1 ? [c0, c1] : [c1, c0]
  const near = (a0: number, a1: number) => along > a0 - runClearance && along < a1 + runClearance
  if (
    found.cards.some(
      ([id, card]) => !own.has(id) && near(card.a0, card.a1) && high > card.c0 - runClearance && low < card.c1 + runClearance,
    )
  ) {
    return false
  }
  // A course crossing the run meets it at a point; one beside it for more than a few samples runs along it.
  for (const course of found.courses.values()) {
    let beside = 0
    for (const point of course) {
      if (Math.abs(frame.along(point) - along) < laneSpacing / 2 && frame.across(point) > low && frame.across(point) < high) beside++
    }
    if (beside > 3) return false
  }
  return true
}

/** The first run at or past `from` (further along) clear of cards and courses; failing that, `from`. */
function runAfter(found: Obstacles, frame: Frame, from: number, c0: number, c1: number, own: ReadonlySet<string>): number {
  for (let along = from; along <= from + 3 * routeRadius; along += 2) if (clearRun(found, frame, along, c0, c1, own)) return along
  return from
}

/** The lane between runs at `high` and `low`: past every card, boundary, route and lane alongside, with room to turn. */
function laneBeside(found: Obstacles, frame: Frame, high: number, low: number, least: number, lanes: readonly Lane[]): number {
  let lane = least
  for (const wall of found.walls) {
    if (wall.a1 > high - routeRadius && wall.a0 < low + routeRadius) lane = Math.max(lane, wall.c1 + edgeNodeSpacing)
  }
  for (const course of found.courses.values()) {
    for (const point of course) {
      if (frame.along(point) > high && frame.along(point) < low) lane = Math.max(lane, frame.across(point) + laneSpacing)
    }
  }
  for (const other of lanes) if (other.a1 > high && other.a0 < low) lane = Math.max(lane, other.lane + laneSpacing)
  return lane
}

interface Lane {
  lane: number
  a0: number
  a1: number
}

/** Out ports already on each card's out face, by bundle, as offsets across from its middle. */
function outPorts(input: CycleRouting, frame: Frame): Map<string, Map<string, number>> {
  const ports = new Map<string, Map<string, number>>()
  for (const edge of input.placed) {
    const port = input.ports.get(edge.id)
    if (!port || !input.boxes.has(edge.from)) continue
    const list = ports.get(edge.from) ?? new Map<string, number>()
    if (!list.has(edge.bundle ?? '')) list.set(edge.bundle ?? '', frame.across(port.from))
    ports.set(edge.from, list)
  }
  return ports
}

/**
 * Routes each back edge: it leaves its source's out face as the source's other relationships of its bundle do, runs
 * through the gap after the source's layer to a lane beside every card the layers between hold, back along it, and
 * through the gap after the target's layer to enter the target's out face near its corner toward the lanes, its
 * arrowhead pointing against the layers. Runs keep clear of cards and off other routes' courses; back edges leaving one
 * card drawn alike share their run, and those spanning fewer layers take the inner lanes. Returns how far across and
 * along the layers they reach.
 */
export function routeBackEdges(input: CycleRouting, frame: Frame): {across: number; along: number} {
  const {routes, ports} = input
  const {at, across, span, breadth} = frame
  const found = obstacles(input, frame)
  const leaving = outPorts(input, frame)
  const entering = new Map<string, number>()
  const runs = new Map<string, number>()
  const lanes: Lane[] = []
  let reachAcross = -Infinity,
    reachAlong = -Infinity
  const far = Math.max(...found.walls.map(wall => wall.c1)) + edgeNodeSpacing
  for (const {edge, sourceBox, targetBox} of byReach(input.back, input, frame)) {
    const own = new Set([edge.from, edge.to])
    // It leaves from the port its source's relationships of its bundle leave from, or one past them toward the lanes.
    const bundles = leaving.get(edge.from) ?? new Map<string, number>()
    const taken = [...bundles.values()]
    const limit = (box: Centred) => breadth(box) / 2 - portInset
    const leave = bundles.get(edge.bundle ?? '') ?? (taken.length ? Math.min(limit(sourceBox), Math.max(...taken) + portSpacing) : 0)
    bundles.set(edge.bundle ?? '', leave)
    leaving.set(edge.from, bundles)
    // It enters from the lanes' end of the out face, inside its corner and a port apart from other back edges, clear of
    // the ports the target's own relationships leave from wherever those are, so it keeps its course while they come
    // and go.
    const into = entering.get(edge.to) ?? 0
    entering.set(edge.to, into + 1)
    const enter = Math.max(-limit(targetBox), limit(targetBox) - into * portSpacing)
    const start = {a: span(sourceBox).a1, c: across(sourceBox) + leave},
      end = {a: span(targetBox).a1, c: across(targetBox) + enter}
    // Back edges leaving one card drawn alike share their run, as one trunk, and part at their lanes.
    const trunk = `${edge.from}\u0000${edge.bundle ?? ''}`
    const low = runs.get(trunk) ?? runAfter(found, frame, start.a + leaveDepth, start.c, far, own)
    runs.set(trunk, low)
    const high = runAfter(found, frame, end.a + enterDepth, end.c, far, own)
    const lane = laneBeside(found, frame, high, low, Math.max(start.c, end.c) + 2 * routeRadius, lanes)
    lanes.push({lane, a0: high, a1: low})
    const lead = at(end.a + arrowHeadReach, end.c)
    const route = joinSplines(
      cornered([at(start.a, start.c), at(low, start.c), at(low, lane), at(high, lane), at(high, end.c), lead]),
      lineSpline(lead, at(end.a, end.c)),
    )
    routes.set(edge.id, route)
    found.courses.set(edge.id, sampleSpline(route, 3))
    ports.set(edge.id, cyclePorts(route, sourceBox, targetBox))
    reachAcross = Math.max(reachAcross, lane)
    reachAlong = Math.max(reachAlong, low)
  }
  return {across: reachAcross, along: reachAlong}
}

/** Back edges whose cards are laid out, with their cards' boxes, those spanning fewer layers first, then by place and ID. */
function byReach(
  back: readonly LayoutEdge[],
  input: CycleRouting,
  frame: Frame,
): {edge: LayoutEdge; sourceBox: Centred; targetBox: Centred; reach: number}[] {
  return back
    .flatMap(edge => {
      const sourceBox = input.boxes.get(edge.from),
        targetBox = input.boxes.get(edge.to)
      return sourceBox && targetBox ? [{edge, sourceBox, targetBox, reach: frame.span(sourceBox).a1 - frame.span(targetBox).a1}] : []
    })
    .toSorted(
      (a, b) =>
        a.reach - b.reach ||
        frame.span(a.sourceBox).c0 - frame.span(b.sourceBox).c0 ||
        compareIds(a.edge.from, b.edge.from) ||
        compareIds(a.edge.to, b.edge.to) ||
        compareIds(a.edge.kind, b.edge.kind) ||
        compareIds(a.edge.id, b.edge.id),
    )
}

/**
 * An orthogonal route as one chain of cubics, each corner a quarter curve of `routeRadius` or as much as its legs
 * allow: half a leg it shares with another corner, all of one at an end. The route's last leg then runs straight into
 * the arrowhead's lead-in, which a transition morphs apart from the rest (see `morphRoute`).
 */
function cornered(polyline: readonly Point[]): Spline {
  const leg = (a: Point, b: Point) => Math.hypot(b.x - a.x, b.y - a.y)
  const toward = (from: Point, to: Point, distance: number) => {
    const length = leg(from, to) || 1
    return {x: from.x + ((to.x - from.x) * distance) / length, y: from.y + ((to.y - from.y) * distance) / length}
  }
  const points: Point[] = []
  for (const point of polyline) {
    const last = points.at(-1)
    if (!last || leg(last, point) > 0.01) points.push(point)
  }
  const [first] = points
  if (!first) return []
  let spline: Spline = [first]
  let cursor = first
  for (let index = 1; index + 1 < points.length; index++) {
    const previous = points[index - 1],
      corner = points[index],
      next = points[index + 1]
    if (!previous || !corner || !next) continue
    // Half a leg another corner shares; all of an end leg.
    const radius = Math.min(
      routeRadius,
      leg(previous, corner) / (index === 1 ? 1 : 2),
      leg(corner, next) / (index + 2 === points.length ? 1 : 2),
    )
    const enter = toward(corner, previous, radius),
      leave = toward(corner, next, radius)
    if (leg(cursor, enter) > 0.01) spline = joinSplines(spline, lineSpline(cursor, enter))
    // A quarter circle's cubic handles are 0.5523 of its radius.
    spline = joinSplines(spline, [enter, toward(enter, corner, radius * 0.5523), toward(leave, corner, radius * 0.5523), leave])
    cursor = leave
  }
  const end = points.at(-1) ?? first
  return leg(cursor, end) > 0.01 ? joinSplines(spline, lineSpline(cursor, end)) : spline
}
