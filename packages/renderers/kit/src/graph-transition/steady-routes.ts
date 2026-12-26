// One course, kept through every layout of a transition, for a relationship between cards that never move that a move
// would otherwise redraw.
import type {Point} from '../edge-arrows.js'
import type {GraphLayout, RoutePorts} from '../layout.js'
import {sampleSpline, type Spline} from '../splines.js'
import {samePoint} from '../tolerance.js'
import {pixelTolerance} from '../constants.js'
import type {GraphFrame} from '../graph-transition.js'
import {extentOf, linesAlong, linesTravel} from './held-lines.js'
import {heldSamples, passedThrough, type MoveWindow} from './held-crossings.js'
import {blockOf, heldLinesDrawn, heldLinesSettled, mergeLines, sameBlock, sameRoute} from './held-routes.js'
import type {Ends} from './timing.js'

/** A course a relationship could keep throughout, with its ports, from the layout that routed it. */
interface Course {
  route: Spline
  ports: RoutePorts | undefined
  from: GraphLayout
}

/** How long a course is, sampled as the checks read it: the shorter of two courses is tried first. */
function courseLength(route: Spline): number {
  let length = 0
  let previous: Point | undefined
  for (const point of sampleSpline(route)) {
    if (previous) length += Math.hypot(point.x - previous.x, point.y - previous.y)
    previous = point
  }
  return length
}

/**
 * Whether a card is the same in every layout: in the same place, as large, not a boundary, and in the same block in
 * each if in one (whose routes are the block's, shared by every card in it).
 */
function stillIn(layouts: readonly GraphLayout[], id: string): boolean {
  const [first] = layouts
  const point = first?.points.get(id),
    size = first?.sizes.get(id)
  if (!first || !point || !size) return false
  const block = blockOf(first, id)
  return layouts.every(layout => {
    const there = layout.points.get(id),
      sized = layout.sizes.get(id)
    if (!there || !sized || layout.groups.has(id) || !samePoint(there, point)) return false
    if (Math.abs(sized.width - size.width) >= pixelTolerance || Math.abs(sized.height - size.height) >= pixelTolerance) return false
    const own = blockOf(layout, id)
    if (!block) return own === undefined
    return sameBlock(block, own)
  })
}

/** Whether `layout` places and sizes the card `id` as `reference` does. */
function placedAlike(layout: GraphLayout, reference: GraphLayout, id: string): boolean {
  const [point, there] = [reference.points.get(id), layout.points.get(id)]
  const [size, sized] = [reference.sizes.get(id), layout.sizes.get(id)]
  if (!point || !there || !size || !sized || !samePoint(point, there)) return false
  return Math.abs(sized.width - size.width) < pixelTolerance && Math.abs(sized.height - size.height) < pixelTolerance
}

/**
 * Whether a layout can draw `key` along `course` as it stands: inside the drawing, through none of its cards, and along
 * no route drawn differently (`looks`) that neither its own course for `key` nor the course's own layout already runs
 * along (see `linesAlong`).
 */
function fits(layout: GraphLayout, key: string, course: Course, looks: ReadonlyMap<string, string>): boolean {
  const points = sampleSpline(course.route)
  const extent = extentOf(points)
  if (extent.left < 0 || extent.top < 0 || extent.right > layout.width || extent.bottom > layout.height) return false
  const cards = [...layout.points].flatMap(([id, point]) => {
    const size = layout.sizes.get(id)
    return size && !layout.groups.has(id) ? [{id, ...point, ...size}] : []
  })
  if (passedThrough(points, cards).length) return false
  const runs = (routes: ReadonlyMap<string, Spline>) => linesAlong(routes, [key], looks).get(key) ?? new Set<string>()
  const allowed = new Set([...runs(layout.routes), ...runs(course.from.routes)])
  return [...runs(new Map(layout.routes).set(key, course.route))].every(other => allowed.has(other))
}

/** `layouts` with `key` drawn along `course` in each. */
function withCourse(layouts: readonly GraphLayout[], key: string, course: Course): GraphLayout[] {
  return layouts.map(layout => {
    const route = layout.routes.get(key)
    if (route && sameRoute(route, course.route)) return layout
    const ports = new Map(layout.ports)
    if (course.ports) ports.set(key, course.ports)
    else ports.delete(key)
    return {...layout, routes: new Map(layout.routes).set(key, course.route), ports}
  })
}

/**
 * The courses `key` (between the cards `edge`) could keep throughout, the union's first (laid out from both revisions,
 * so a comparison and its mirror pick alike), then the stages' own, shortest first: each from a layout that places both
 * cards as the stages do, so it reaches them.
 */
function coursesOf(key: string, edge: Ends, layouts: readonly GraphLayout[], union: GraphLayout | undefined): Course[] {
  // Only a layout that places both cards where every stage does routed a course that reaches them there.
  const course = (layout: GraphLayout): Course[] => {
    const route = layout.routes.get(key)
    const reference = layouts[0]
    if (!route || !reference || ![edge.from, edge.to].every(id => placedAlike(layout, reference, id))) return []
    return [{route, ports: layout.ports.get(key), from: layout}]
  }
  const own = layouts
    .flatMap(course)
    .map(each => ({...each, length: courseLength(each.route)}))
    .toSorted((a, b) => a.length - b.length || JSON.stringify(a.route).localeCompare(JSON.stringify(b.route)))
  const courses: Course[] = []
  for (const each of [...(union ? course(union) : []), ...own]) {
    if (!courses.some(known => sameRoute(known.route, each.route))) courses.push(each)
  }
  return courses
}

/** Whether any move redraws a route in `after` that it doesn't in `before` (both by move). */
const newlyRedrawn = (after: readonly ReadonlySet<string>[], before: readonly ReadonlySet<string>[]) =>
  after.some((redrawn, index) => [...redrawn].some(key => !before[index]?.has(key)))

/** What a transition needs to read its moves: its moves, which routes each redraws, and its frames. */
interface Moves {
  moves: readonly MoveWindow[]
  redrawnBy: (before: GraphLayout, after: GraphLayout, move: MoveWindow) => ReadonlySet<string>
  frame: (stages: readonly GraphLayout[]) => (progress: number) => GraphFrame
}

/**
 * Whether, kept on `course` (in `tried`, the stages with it), `key` is drawn through a card or along a route drawn
 * differently (`looks`) at any frame across a move that the stages as they were (`current`) don't already draw it
 * along, or at rest: a route moving past it mid-move can lie along it though every layout keeps them apart, as
 * `heldLinesDrawn` reads the held union. Read as `heldSamples` reads the moves into and out of each stage; a move too
 * long to read closely enough counts as a clash.
 */
function movesClash(
  key: string,
  course: Course,
  current: readonly GraphLayout[],
  tried: readonly GraphLayout[],
  looks: ReadonlyMap<string, string>,
  {moves, redrawnBy, frame}: Moves,
): boolean {
  const near = [{route: course.route, look: looks.get(key) ?? ''}]
  const travel = (from: GraphLayout, to: GraphLayout, move: MoveWindow) => linesTravel(from, to, near, looks, redrawnBy(from, to, move))
  const samples = new Set<number>()
  for (const layout of new Set(tried)) {
    const read = heldSamples(tried, moves, layout, travel)
    if (!read) return true
    for (const sample of read) samples.add(sample)
  }
  const at = [...samples].toSorted((a, b) => a - b)
  const keys = new Set([key])
  const [first, last] = [tried[0], tried.at(-1)]
  const settled = first && last ? heldLinesSettled(first, last, keys, looks) : new Map<string, Set<string>>()
  const passing = mergeLines(settled, ...heldLinesDrawn(frame(current), keys, at, looks).along)
  return heldLinesDrawn(frame(tried), keys, at, looks, passing).crossing.size > 0
}

/**
 * Steadies `stages` in place: a relationship drawn alike at both ends (`kept`, by route key) between cards that never
 * move, which a move would redraw (`redrawnBy`, the routes one of `moves` redraws between the stages either side of
 * it), keeps one course through every layout, when one fits them all. The router lays out each stage alone, so a card
 * arriving elsewhere can send such a route round the other side of a card that stays put: no morph carries a route
 * across a card, so it would fade out on one course and in on the other while nothing it joins moved. Each
 * relationship, in key order, takes the first course (`coursesOf`) after which no move redraws it, no move redraws a
 * route it didn't, and no frame across a move draws it through a card or along another (`movesClash`, read from the
 * transition's `frame`), so the routes redrawn only ever get fewer; one no course does that for keeps the router's
 * courses. `union` is the union's layout, whose course is tried first.
 */
export function steadyRoutes(
  stages: GraphLayout[],
  union: GraphLayout | undefined,
  kept: ReadonlySet<string>,
  ends: ReadonlyMap<string, Ends>,
  looks: ReadonlyMap<string, string>,
  transition: Moves,
): void {
  const {moves, redrawnBy} = transition
  // The routes each move redraws, between the stages either side of it.
  const redrawn = (laid: readonly GraphLayout[]) =>
    moves.map((move, index) => {
      const [from, to] = [laid[index], laid[index + 1]]
      return from && to ? redrawnBy(from, to, move) : new Set<string>()
    })
  const original = [...new Set(stages)]
  if (original.length < 2) return
  const steady = (key: string) => {
    const edge = ends.get(key)
    if (!edge || !kept.has(key)) return false
    if (original.some(layout => !layout.routes.has(key) || layout.shared.has(key))) return false
    return stillIn(original, edge.from) && stillIn(original, edge.to)
  }
  let layouts = original
  let current = stages
  let redraws = redrawn(current)
  const candidates = new Set(redraws.flatMap(each => [...each]))
  for (const key of [...candidates].filter(steady).toSorted()) {
    const edge = ends.get(key)
    if (!edge) continue
    for (const course of coursesOf(key, edge, layouts, union)) {
      if (!layouts.every(layout => fits(layout, key, course, looks))) continue
      const trial = withCourse(layouts, key, course)
      const replacement = new Map(layouts.map((layout, index) => [layout, trial[index] ?? layout]))
      const tried = current.map(stage => replacement.get(stage) ?? stage)
      const after = redrawn(tried)
      if (after.some(each => each.has(key)) || newlyRedrawn(after, redraws)) continue
      if (movesClash(key, course, current, tried, looks, transition)) continue
      layouts = trial
      current = tried
      redraws = after
      break
    }
  }
  stages.splice(0, stages.length, ...current)
}
