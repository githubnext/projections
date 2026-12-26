// One course, kept through every layout of a transition, for a relationship between cards that never move that a move
// would otherwise redraw.
import type {Point} from '../edge-arrows.js'
import type {GraphLayout, RoutePorts} from '../layout.js'
import {sampleSpline, type Spline} from '../splines.js'
import {samePoint} from '../tolerance.js'
import {pixelTolerance} from '../constants.js'
import {extentOf, linesAlong} from './held-lines.js'
import {passedThrough, type MoveWindow} from './held-crossings.js'
import {blockOf, sameBlock, sameRoute} from './held-routes.js'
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
 * The courses `key` could keep throughout, the union's first (laid out from both revisions, so a comparison and its
 * mirror pick alike), then the stages' own, shortest first.
 */
function coursesOf(key: string, layouts: readonly GraphLayout[], union: GraphLayout | undefined): Course[] {
  const course = (layout: GraphLayout): Course[] => {
    const route = layout.routes.get(key)
    return route ? [{route, ports: layout.ports.get(key), from: layout}] : []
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

/** Whether `after` redraws a route `before` doesn't. */
const newlyRedrawn = (after: ReadonlySet<string>, before: ReadonlySet<string>) => [...after].some(key => !before.has(key))

/**
 * Steadies `stages` in place: a relationship drawn alike at both ends (`kept`, by route key) between cards that never
 * move, which a move would redraw (`redrawnBy`, the routes one of `moves` redraws between the stages either side of
 * it), keeps one course through every layout, when one fits them all. The router lays out each stage alone, so a card
 * arriving elsewhere can send such a route round the other side of a card that stays put: no morph carries a route
 * across a card, so it would fade out on one course and in on the other while nothing it joins moved. Each
 * relationship, in key order, takes the first course (`coursesOf`) after which it is no longer redrawn and nothing
 * newly is, so the routes redrawn only ever get fewer; one no course does that for keeps the router's courses. `union`
 * is the union's layout, whose course is tried first.
 */
export function steadyRoutes(
  stages: GraphLayout[],
  union: GraphLayout | undefined,
  kept: ReadonlySet<string>,
  ends: ReadonlyMap<string, Ends>,
  looks: ReadonlyMap<string, string>,
  moves: readonly MoveWindow[],
  redrawnBy: (before: GraphLayout, after: GraphLayout, move: MoveWindow) => ReadonlySet<string>,
): void {
  // Every route a move between two of `laid` redraws: each move runs between the stages either side of it.
  const redrawn = (laid: readonly GraphLayout[]) => {
    const found = new Set<string>()
    for (const [index, move] of moves.entries()) {
      const [from, to] = [laid[index], laid[index + 1]]
      if (from && to) for (const key of redrawnBy(from, to, move)) found.add(key)
    }
    return found
  }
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
  for (const key of [...redraws].filter(steady).toSorted()) {
    for (const course of coursesOf(key, layouts, union)) {
      if (!layouts.every(layout => fits(layout, key, course, looks))) continue
      const trial = withCourse(layouts, key, course)
      const replacement = new Map(layouts.map((layout, index) => [layout, trial[index] ?? layout]))
      const tried = current.map(stage => replacement.get(stage) ?? stage)
      const after = redrawn(tried)
      if (after.has(key) || newlyRedrawn(after, redraws)) continue
      layouts = trial
      current = tried
      redraws = after
      break
    }
  }
  stages.splice(0, stages.length, ...current)
}
