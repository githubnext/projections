// A switch between the Changes scope and All, moved: each card from where the old scope's layout put it to where the new
// one does, each module's frame with its cards, each arrow's route with them, and what only the new layout draws fading
// in, on the kit's view change clock (`useScopeMorph`).
import {
  followEndpoints,
  morphRoute,
  pathSpline,
  routesMorph,
  splinePath,
  type Point,
  type Spline,
} from '@githubnext/projections-renderer-kit'
import {showsAfter} from '@githubnext/projections-renderer-sdk/crossover'
import type {DiDiffUnit} from './diff-model.js'
import {splitBetween} from './scope-split.js'
import type {LinkRoute} from './card.js'
import type {ModuleFrame} from './module-frames.js'
import type {DiLinkFrame} from './transition.js'
import type {DiFold} from './modules.js'
import {carriedStillPx, moduleFrameMetrics, routeSplineCache} from './constants.js'
import {diMetrics} from './geometry.js'
import {scopePresence} from './scope-presence.js'
import {linkRecords} from './scope-links.js'
import {samePath, translatedPath} from './route-paths.js'

/** A box, layout units. */
interface Box {
  x: number
  y: number
  width: number
  height: number
}

/** What a diff draws that moves: its cards, its arrows' routes, its modules' frames and its bounds. */
export interface DiPicture {
  units: readonly DiDiffUnit[]
  routes: ReadonlyMap<string, LinkRoute>
  frames: readonly ModuleFrame[]
  bounds: Box
  /** The links it draws, by their records: each arrow's ends and how it is drawn. */
  links: readonly DiLinkFrame[]
  /** The folds among its cards (`FoldCards`), by card. */
  folds: ReadonlyMap<string, DiFold>
  /**
   * How present each card, arrow (by its key) and frame (`frame:` and its module) only one layout draws is: fading in
   * if only the new one draws it, out if only the old one did.
   */
  arriving: ReadonlyMap<string, number>
}

/** The cards an arrow joins, by its key. */
export type ArrowEnds = ReadonlyMap<string, {from: string; to: string}>

const mixed = (a: number, b: number, mix: number) => a + (b - a) * mix
const between = (a: Point, b: Point, mix: number): Point => ({x: mixed(a.x, b.x, mix), y: mixed(a.y, b.y, mix)})
const boxBetween = (a: Box, b: Box, mix: number): Box => ({
  x: mixed(a.x, b.x, mix),
  y: mixed(a.y, b.y, mix),
  width: mixed(a.width, b.width, mix),
  height: mixed(a.height, b.height, mix),
})
const shifted = (point: Point, by: Point): Point => ({x: point.x + by.x, y: point.y + by.y})

const splines = new Map<string, Spline | null>()

/** A route's course from its path data (`pathSpline`), read once per path however many frames draw it. */
function splineOf(route: LinkRoute): Spline | undefined {
  if (!splines.has(route.d)) {
    if (splines.size >= routeSplineCache) splines.clear()
    splines.set(route.d, pathSpline(route.d) ?? null)
  }
  return splines.get(route.d) ?? undefined
}

/**
 * A route `mix` of the way from `was` to `now`: a square one corner by corner, so it stays square (the kit's
 * `morphRoute`), its ends and head moved with it; `now` itself where the two are the same, or either isn't read.
 */
function routeBetween(was: LinkRoute, now: LinkRoute, mix: number): LinkRoute {
  if (samePath(was.d, now.d)) return now
  const [a, b] = [splineOf(was), splineOf(now)]
  if (!a || !b) return now
  return {
    ...now,
    d: splinePath(morphRoute(a, b, mix)),
    start: between(was.start, now.start, mix),
    base: between(was.base, now.base, mix),
    end: between(was.end, now.end, mix),
  }
}

/** A route carried with its cards, `source` and `target` away from where it was laid out, square run by run (`followEndpoints`). */
function routeCarried(route: LinkRoute, source: Point, target: Point): LinkRoute {
  // Its cards where it was laid out for them: drawn as it is.
  if (Math.max(Math.abs(source.x), Math.abs(source.y), Math.abs(target.x), Math.abs(target.y)) < carriedStillPx) return route
  const spline = splineOf(route)
  return {
    ...route,
    d: spline ? splinePath(followEndpoints(spline, source, target)) : translatedPath(route.d, target),
    start: shifted(route.start, source),
    base: shifted(route.base, target),
    end: shifted(route.end, target),
  }
}

/**
 * `picture` as drawn in `bounds`: each card, frame and route moved by how far `bounds`' origin is from its own, so it
 * sits where it did in its own drawing.
 */
export function rebased(picture: DiPicture, bounds: Box): DiPicture {
  const by = {x: bounds.x - picture.bounds.x, y: bounds.y - picture.bounds.y}
  if (!by.x && !by.y) return picture
  const routes = new Map(
    [...picture.routes].map(([key, route]) => {
      return [
        key,
        {
          ...route,
          d: translatedPath(route.d, by),
          start: shifted(route.start, by),
          base: shifted(route.base, by),
          end: shifted(route.end, by),
        },
      ]
    }),
  )
  return {
    ...picture,
    units: picture.units.map(unit => ({...unit, x: unit.x + by.x, y: unit.y + by.y})),
    frames: picture.frames.map(frame => ({...frame, x: frame.x + by.x, y: frame.y + by.y})),
    routes,
    bounds,
  }
}

/**
 * The picture `mix` (0 to 1) of the way from `from` to `to`: a card or module frame both draw moves and resizes between
 * them, an arrow both draw moves through its points from one route to the other
 * if it leaves and reaches its cards by the same faces in both (`sameFaces`), and a card, frame or arrow only
 * `to` draws, or an arrow whose faces change, stands where it goes, fading in (`arrivalPresence`), an arrow carried with the cards it joins (`ends`) while they
 * move, so it never hangs off one on its way. It is drawn in `to`'s bounds, `from` moved into them (`rebased`).
 */
export function morphPicture(given: DiPicture, to: DiPicture, mix: number, ends: ArrowEnds): DiPicture {
  // Drawn in the new layout's bounds, so the drawing is the size and place the stage lays out, the old picture moved to
  // sit in them where it sat in its own.
  const from = rebased(given, to.bounds)
  const arriving = new Map<string, number>()
  const {comes, stays, leaves, redrawn} = scopePresence(from.arriving, arriving, mix)
  const gone = (key: string) => (arriving.get(key) ?? 1) <= 0
  const oldFrames = new Map(from.frames.map(frame => [frame.module, frame]))
  const newModules = new Set(to.frames.map(frame => frame.module))
  const frames = to.frames.map(frame => {
    const old = oldFrames.get(frame.module)
    if (old) {
      stays(`frame:${frame.module}`)
      return {...frame, ...boxBetween(old, frame, mix)}
    }
    arriving.set(`frame:${frame.module}`, comes)
    return frame
  })
  for (const frame of from.frames) {
    if (newModules.has(frame.module)) continue
    leaves(`frame:${frame.module}`)
    if (!gone(`frame:${frame.module}`)) frames.push(frame)
  }
  // The frames each card sits in as the old layout and as drawn now, by the same order (`arrivingIn`).
  const oldOrder = from.frames.map(frame => frames.find(each => each.module === frame.module) ?? frame)
  const was = new Map(from.units.map(unit => [unit.id, unit]))
  const newUnits = new Set(to.units.map(unit => unit.id))
  const leaving = from.units.flatMap(unit => {
    if (newUnits.has(unit.id)) return []
    leaves(unit.id)
    return [arrivingIn(unit, from.frames, oldOrder)]
  })
  const units = to.units.map(unit => {
    const old = was.get(unit.id)
    if (!old) arriving.set(unit.id, comes)
    if (!old) return arrivingIn(unit, to.frames, frames)
    stays(unit.id)
    const split = splitBetween(old, unit, mix)
    return {
      ...unit,
      ...(split ? {scopeSplit: split} : {}),
      x: mixed(old.x, unit.x, mix),
      y: mixed(old.y, unit.y, mix),
      width: mixed(old.width, unit.width, mix),
      // A card that grows (a listing with more rows in All) grows as it moves, so its arrows' ports, which move between
      // the two, stay on it.
      height: mixed(old.height, unit.height, mix),
    }
  })
  // What has faded out altogether is drawn no more, so nothing unseen can be focused or clicked; arrivals stay drawn.
  units.push(...leaving.filter(unit => !gone(unit.id)))
  const drawn = new Map(units.map(unit => [unit.id, unit]))
  const target = new Map(to.units.map(unit => [unit.id, unit]))
  // How far `point`, on the card `to` puts at `id`, is drawn from there: at the same place on the card as drawn, which
  // may be smaller or larger as well as elsewhere.
  const away = (id: string | undefined, point: Point): Point => {
    const now = id === undefined ? undefined : drawn.get(id)
    const end = id === undefined ? undefined : target.get(id)
    if (!now || !end) return {x: 0, y: 0}
    const [across, down] = [end.width ? now.width / end.width : 1, end.height ? now.height / end.height : 1]
    const [top, endTop] = [now.y - diMetrics.height / 2, end.y - diMetrics.height / 2]
    return {x: now.x + (point.x - end.x) * across - point.x, y: top + (point.y - endTop) * down - point.y}
  }
  // How far `point`, on the card the old layout put at `id`, is drawn from there: carried from where the card was to
  // where it is drawn now, at the same place on it.
  const fromOld = (id: string | undefined, point: Point): Point => {
    const now = id === undefined ? undefined : drawn.get(id)
    const then = id === undefined ? undefined : was.get(id)
    if (!now || !then) return {x: 0, y: 0}
    const [across, down] = [then.width ? now.width / then.width : 1, then.height ? now.height / then.height : 1]
    const [top, thenTop] = [now.y - diMetrics.height / 2, then.y - diMetrics.height / 2]
    return {x: now.x + (point.x - then.x) * across - point.x, y: top + (point.y - thenTop) * down - point.y}
  }
  // An arrow's ends as the old layout drew it, and whether it joins the same cards now (`linkRecords`).
  const records = linkRecords(from.links, to.links, ends)
  const {oldEnds, sameEnds} = records
  // The arrows still drawn on their old course, whose old records (their ends) go with them.
  const onOldCourse = new Set<string>()
  const routes = new Map(
    [...to.routes].map(([key, route]) => {
      const old = from.routes.get(key)
      const joined = ends.get(key)
      // One that moves square corner by corner (`routesMorph`) between faces it keeps morphs. One whose faces change (a
      // cycle broken turns an arrow from up to down), or whose courses can't be matched corner by corner, is drawn
      // again: out on its old course with its cards, then in on its new one (`redrawPresence`), so it never crosses its
      // cards or cuts a corner on the way.
      const [a, b] = [old && splineOf(old), splineOf(route)]
      const morphs = old !== undefined && (!a || !b || routesMorph(a, b))
      if (old && morphs && (!joined || (sameEnds(key, joined) && sameFaces(old, route, was, target, joined)))) {
        stays(key)
        return [key, routeBetween(old, route, mix)]
      }
      if (old && joined) {
        redrawn(key)
        if (!showsAfter(mix)) onOldCourse.add(key)
        return [
          key,
          showsAfter(mix)
            ? routeCarried(route, away(joined.from, route.start), away(joined.to, route.end))
            : routeCarried(old, fromOld(oldEnds(key)?.from, old.start), fromOld(oldEnds(key)?.to, old.end)),
        ]
      }
      arriving.set(key, comes)
      return [key, routeCarried(route, away(joined?.from, route.start), away(joined?.to, route.end))]
    }),
  )
  // Their ends from their own records: the new scope's links may not hold them.
  for (const [key, route] of from.routes) {
    if (routes.has(key)) continue
    const joined = oldEnds(key)
    leaves(key)
    if (!gone(key)) routes.set(key, routeCarried(route, fromOld(joined?.from, route.start), fromOld(joined?.to, route.end)))
  }
  const leavingIds = new Set(leaving.map(unit => unit.id))
  return {
    units,
    routes,
    frames,
    bounds: to.bounds,
    links: records.drawn(onOldCourse, key => routes.has(key)),
    folds: new Map([...to.folds, ...[...from.folds].filter(([id]) => leavingIds.has(id))]),
    arriving,
  }
}

/** `unit`'s card box: centred across on `x`, its top `diMetrics.height / 2` above `y`. */
const cardBox = (unit: DiDiffUnit): Box => ({
  x: unit.x - unit.width / 2,
  y: unit.y - diMetrics.height / 2,
  width: unit.width,
  height: unit.height,
})

const within = (inner: Box, outer: Box) =>
  inner.x >= outer.x &&
  inner.y >= outer.y &&
  inner.x + inner.width <= outer.x + outer.width &&
  inner.y + inner.height <= outer.y + outer.height

const clamped = (value: number, low: number, high: number) => Math.min(Math.max(value, low), Math.max(low, high))

/** Where a module frame's cards sit: inside its padding, below its label's band. */
function contentBox(frame: ModuleFrame): {x: number; y: number; width: number; height: number} {
  const {pad, header} = moduleFrameMetrics
  return {
    x: frame.x + pad,
    y: frame.y + header,
    width: Math.max(0, frame.width - 2 * pad),
    height: Math.max(0, frame.height - header - pad),
  }
}

/**
 * A card only the new layout draws, in the module frame it sits in there (`ends`, the new layout's frames) as that frame
 * is drawn now (`drawn`, by the same order): at the same share of the way across and down the frame's room for cards
 * (`contentBox`), kept inside it, so it never fades in outside its own module, or over its label, while the module moves
 * or grows. One outside every frame stands where it goes.
 */
function arrivingIn(unit: DiDiffUnit, ends: readonly ModuleFrame[], drawn: readonly ModuleFrame[]): DiDiffUnit {
  const box = cardBox(unit)
  const index = ends.findIndex(frame => within(box, frame))
  const [endFrame, nowFrame] = [ends[index], drawn[index]]
  if (!endFrame || !nowFrame) return unit
  const [end, now] = [contentBox(endFrame), contentBox(nowFrame)]
  if (!end.width || !end.height) return unit
  // No wider or taller than the module's room is drawn: what it holds past that shows as the module grows (`Growing`).
  const width = Math.min(box.width, now.width)
  const height = Math.min(box.height, now.height)
  const left = clamped(now.x + ((box.x - end.x) * now.width) / end.width, now.x, now.x + now.width - width)
  const top = clamped(now.y + ((box.y - end.y) * now.height) / end.height, now.y, now.y + now.height - height)
  return {...unit, x: left + width / 2, y: top + diMetrics.height / 2, width, height}
}

/** The face of `unit`'s card `point` is on, or nearest: across (left or right) or along (top or bottom), and which side. */
function faceOf(point: Point, unit: DiDiffUnit | undefined): string {
  if (!unit || unit.width === 0 || unit.height === 0) return ''
  const top = unit.y - diMetrics.height / 2
  const [dx, dy] = [(point.x - unit.x) / unit.width, (point.y - (top + unit.height / 2)) / unit.height]
  if (Math.abs(dx) >= Math.abs(dy)) return dx < 0 ? 'left' : 'right'
  return dy < 0 ? 'top' : 'bottom'
}

/** Whether a route leaves its source card and reaches its target card by the same faces in both pictures. */
function sameFaces(
  old: LinkRoute,
  route: LinkRoute,
  was: ReadonlyMap<string, DiDiffUnit>,
  now: ReadonlyMap<string, DiDiffUnit>,
  {from, to}: {from: string; to: string},
): boolean {
  const faces = (at: LinkRoute, cards: ReadonlyMap<string, DiDiffUnit>) =>
    `${faceOf(at.start, cards.get(from))} ${faceOf(at.end, cards.get(to))}`
  return faces(old, was) === faces(route, now)
}

/** How far the farthest card both pictures draw moves from one to the other within the drawing, layout units. */
export function pictureTravel(given: DiPicture, to: DiPicture): number {
  const by = {x: to.bounds.x - given.bounds.x, y: to.bounds.y - given.bounds.y}
  const was = new Map(given.units.map(unit => [unit.id, {x: unit.x + by.x, y: unit.y + by.y}]))
  let farthest = 0
  for (const unit of to.units) {
    const old = was.get(unit.id)
    if (old) farthest = Math.max(farthest, Math.hypot(unit.x - old.x, unit.y - old.y))
  }
  return farthest
}

/** A scale the stage holds (`StageZoomOptions.hold`), told from another by its key. */
export interface HeldScale {
  key: unknown
  scale: number
}

/**
 * The scale the stage holds: `earlier`, the view's own (a module opened or folded again), if the person set it since the
 * last scope switch began, as their latest choice; else the switch's (`held`) while it holds. The view's own hold from
 * before the switch (`superseded` is its key) is a scale the person has left, so it isn't restored after.
 */
export function stageHold(held: HeldScale | undefined, earlier: HeldScale | undefined, superseded: unknown): HeldScale | undefined {
  return earlier && earlier.key !== superseded ? earlier : held
}

/**
 * `links` as present as a scope switch has brought them in (`DiPicture.arriving`, by key): each arriving link's opacity
 * scaled by its presence, the rest as they are, all in their order, so the raised links keep one ranking
 * (`raisedEdges`) and an arriving arrow's raised shaft and origin fade in with it.
 */
export function arrivingLinks<Link extends {key: string; opacity: number}>(
  links: readonly Link[],
  arriving: ReadonlyMap<string, number>,
): Link[] {
  return links.map(link => {
    const presence = arriving.get(link.key)
    return presence === undefined ? link : {...link, opacity: link.opacity * presence}
  })
}
