// A switch between the Changes scope and All, moved: the cards from where the old scope's layout put them to where the
// new one does, the arrows' routes with them, and what only the new layout draws fading in, on the kit's view change
// clock (`useViewMorph`).
import {
  arrivalPresence,
  followEndpoints,
  morphRoute,
  redrawPresence,
  routesMorph,
  type GraphLayout,
  type Point,
} from '@githubnext/projections-renderer-kit'
import {showsAfter} from '@githubnext/projections-renderer-sdk/crossover'
import {drawingBetween, leavingPresence, type Drawing} from './scope-leaving.js'

const mixed = (a: number, b: number, mix: number) => a + (b - a) * mix

/** A card's size, CSS px. */
export interface CardSize {
  width: number
  height: number
}

/** A note one layout draws on a card and the other doesn't (the needs it leaves out): how many, and how present. */
export interface MovingNote {
  count: number
  presence: number
}

/**
 * A layout moving to another: the layout drawn, how present each card and arrow only it draws is (0 to 1), each card's
 * size as drawn, and each card's note on the needs it leaves out (`hiddenNeedsIn`).
 */
export interface MovingLayout<
  Node extends {id: string} = {id: string},
  Link extends {key: string; from: string; to: string} = {key: string; from: string; to: string},
> {
  layout: GraphLayout
  arriving: ReadonlyMap<string, number>
  sizes?: ReadonlyMap<string, CardSize> | undefined
  needs?: ReadonlyMap<string, MovingNote> | undefined
  /** The rows and links drawn: the layout's, and while they fade, the cards and arrows only the one left drew. */
  drawing?: Drawing<Node, Link> | undefined
}

/** A layout at rest: everything it draws fully present, its cards at their sizes, with their notes. */
export const restingLayout = <Node extends {id: string}, Link extends {key: string; from: string; to: string}>(
  layout: GraphLayout,
  sizes?: ReadonlyMap<string, CardSize>,
  needs?: ReadonlyMap<string, number>,
  drawing?: Drawing<Node, Link>,
): MovingLayout<Node, Link> => ({
  layout,
  arriving: new Map(),
  ...(sizes ? {sizes} : {}),
  ...(drawing ? {drawing} : {}),
  ...(needs ? {needs: new Map([...needs].map(([id, count]) => [id, {count, presence: 1}]))} : {}),
})

/** Each card's size `mix` of the way from `from`'s to `to`'s, where both draw it; `to`'s where only it does. */
function sizesBetween(from: MovingLayout, to: MovingLayout, mix: number): Map<string, CardSize> | undefined {
  if (!to.sizes) return undefined
  const sizes = new Map(
    [...to.sizes].map(([id, size]) => {
      const was = from.sizes?.get(id)
      return [id, was ? {width: mixed(was.width, size.width, mix), height: mixed(was.height, size.height, mix)} : size]
    }),
  )
  // A card only `from` drew keeps its size while it fades.
  for (const [id, size] of from.sizes ?? []) if (!sizes.has(id)) sizes.set(id, size)
  return sizes
}

/**
 * Each card's note `mix` of the way from `from` to `to`: one both draw stays (rising to whole from as present as it
 * was), one only `to` draws grows in, and one only `from` drew shrinks away, so a card grows or shrinks with it.
 */
function needsBetween(from: MovingLayout, to: MovingLayout, mix: number): Map<string, MovingNote> {
  const needs = new Map<string, MovingNote>()
  for (const [id, note] of to.needs ?? []) {
    const was = from.needs?.get(id)?.presence ?? 0
    needs.set(id, {count: note.count, presence: mixed(was, 1, mix)})
  }
  for (const [id, note] of from.needs ?? []) {
    const presence = note.presence * (1 - mix)
    if (!needs.has(id) && presence > 0) needs.set(id, {count: note.count, presence})
  }
  return needs
}

/** The cards an arrow joins, by its key. */
export type ArrowEnds = ReadonlyMap<string, {from: string; to: string}>

const still: Point = {x: 0, y: 0}

/**
 * The frame `mix` (0 to 1) of the way from `from` to `to`: a card both draw moves between its centres, an arrow both
 * draw morphs its route square, corner by corner (`morphRoute`), or is drawn again where it can't be, and a card only `to` draws stands where `to` puts it, fading in
 * (`arrivalPresence`); one `from` drew still fading in goes on from as present as it was. An arrow only `to` draws fades in too, its route carried with the cards it joins (`ends`) while
 * they move (`followEndpoints`), so it never hangs off a card still on its way. Each card's size moves between the two,
 * and a note only one draws grows in or shrinks away (`needsBetween`). The rest of `to` (its size, its groups) is drawn
 * at once.
 */
export function morphLayout<Node extends {id: string}, Link extends {key: string; from: string; to: string}>(
  from: MovingLayout<Node, Link>,
  to: MovingLayout<Node, Link>,
  mix: number,
  ends: ArrowEnds = new Map(),
): MovingLayout<Node, Link> {
  const was = from.layout,
    now = to.layout
  const arriving = new Map<string, number>()
  // How present `from` drew a card or arrow still fading in (1: wholly), so a move that replaces another mid-fade (a
  // switch reversed, say) goes on from there rather than flashing it in.
  const presentWas = (key: string) => from.arriving.get(key) ?? 1
  // Something both draw rises to wholly present from where `from` drew it.
  const rises = (key: string) => {
    if (presentWas(key) < 1) arriving.set(key, mixed(presentWas(key), 1, mix))
  }
  const points = new Map(
    [...now.points].map(([id, point]) => {
      const old = was.points.get(id)
      if (old) rises(id)
      else arriving.set(id, arrivalPresence(mix, false))
      return [id, old ? {x: mixed(old.x, point.x, mix), y: mixed(old.y, point.y, mix)} : point]
    }),
  )
  // A card only `from` drew stays where it was, fading out.
  for (const [id, point] of was.points) {
    const presence = now.points.has(id) ? 0 : leavingPresence(mix, presentWas(id))
    if (presence <= 0) continue
    points.set(id, point)
    arriving.set(id, presence)
  }
  // How far a card is drawn from where `to` puts it.
  const away = (id: string | undefined): Point => {
    const drawn = id === undefined ? undefined : points.get(id)
    const point = id === undefined ? undefined : now.points.get(id)
    return drawn && point ? {x: drawn.x - point.x, y: drawn.y - point.y} : still
  }
  // Each card's size as drawn, between the two layouts'.
  const sizes = sizesBetween(from, to, mix)
  // How far `point`, on the card `from` put at `id`, is drawn from there: at the same place on the card as drawn, at
  // its size as drawn, so a route on its old course stays on the card's face.
  const fromWas = (id: string, point: Point | undefined): Point => {
    const [drawn, centre, size] = [points.get(id), was.points.get(id), was.sizes.get(id)]
    const sized = sizes?.get(id) ?? now.sizes.get(id)
    if (!drawn || !centre || !point) return still
    const ratio = (then: number | undefined, later: number | undefined) => (then !== undefined && then > 0 ? (later ?? then) / then : 1)
    const [across, down] = [ratio(size?.width, sized?.width), ratio(size?.height, sized?.height)]
    return {x: drawn.x + (point.x - centre.x) * across - point.x, y: drawn.y + (point.y - centre.y) * down - point.y}
  }
  const routes = new Map(
    [...now.routes].map(([key, route]) => {
      const old = was.routes.get(key)
      const joined = ends.get(key)
      // A route whose ends leave or reach its cards by the same faces, whose cards keep their size, and which moves
      // square corner by corner (`routesMorph`), morphs. One whose faces change (the layout turned from left to right
      // to top to bottom), whose card resizes (its faces move as it grows or shrinks), or whose course another way
      // can't carry square, is drawn again: on its old course with its cards, fading out, then on its new one, fading
      // in (`redrawPresence`), so it never crosses or leaves its cards, or cuts a corner, on the way.
      const steady = !joined || (sameFaces(old ?? route, route, was, now, joined) && sameSizes(was, now, joined))
      if (old && steady && routesMorph(old, route)) {
        rises(key)
        return [key, morphRoute(old, route, mix)]
      }
      if (old && joined) {
        // Its old course fades out from as present as it was drawn.
        arriving.set(key, showsAfter(mix) ? redrawPresence(mix) : redrawPresence(mix) * presentWas(key))
        return [
          key,
          showsAfter(mix)
            ? followEndpoints(route, away(joined.from), away(joined.to))
            : followEndpoints(old, fromWas(joined.from, old[0]), fromWas(joined.to, old.at(-1))),
        ]
      }
      arriving.set(key, arrivalPresence(mix, false))
      return [key, followEndpoints(route, away(joined?.from), away(joined?.to))]
    }),
  )
  // An arrow only `from` drew stays on its old course, carried with its cards, fading out.
  const left = new Map((from.drawing?.links ?? []).map(link => [link.key, link]))
  for (const [key, old] of was.routes) {
    const presence = now.routes.has(key) ? 0 : leavingPresence(mix, presentWas(key))
    const joined = left.get(key)
    if (presence <= 0) continue
    routes.set(key, joined ? followEndpoints(old, fromWas(joined.from, old[0]), fromWas(joined.to, old.at(-1))) : old)
    arriving.set(key, presence)
  }
  const drawing =
    to.drawing &&
    drawingBetween(
      from.drawing,
      to.drawing,
      id => points.has(id),
      key => routes.has(key),
    )
  return {
    layout: {...now, points, routes},
    arriving,
    ...(drawing ? {drawing} : {}),
    ...(sizes ? {sizes} : {}),
    needs: needsBetween(from, to, mix),
  }
}

/** The face of a card a point is on, or nearest: across (left or right) or along (top or bottom), and which side. */
function faceOf(point: Point, centre: Point | undefined, size: {width: number; height: number} | undefined): string {
  if (!centre || !size || size.width === 0 || size.height === 0) return ''
  const [dx, dy] = [(point.x - centre.x) / size.width, (point.y - centre.y) / size.height]
  if (Math.abs(dx) >= Math.abs(dy)) return dx < 0 ? 'left' : 'right'
  return dy < 0 ? 'top' : 'bottom'
}

/** Whether a route leaves its source card and reaches its target card by the same faces in both layouts. */
function sameFaces(
  old: readonly Point[],
  route: readonly Point[],
  was: GraphLayout,
  now: GraphLayout,
  {from, to}: {from: string; to: string},
): boolean {
  const ends = (points: readonly Point[], layout: GraphLayout) => {
    const [first, last] = [points[0], points.at(-1)]
    if (!first || !last) return ''
    return `${faceOf(first, layout.points.get(from), layout.sizes.get(from))} ${faceOf(last, layout.points.get(to), layout.sizes.get(to))}`
  }
  return ends(old, was) === ends(route, now)
}

/** Whether the cards a route joins are the same size in both layouts. */
function sameSizes(was: GraphLayout, now: GraphLayout, {from, to}: {from: string; to: string}): boolean {
  return [from, to].every(id => {
    const [a, b] = [was.sizes.get(id), now.sizes.get(id)]
    return a === undefined || b === undefined || (a.width === b.width && a.height === b.height)
  })
}

/** How far the farthest card both layouts draw moves from one to the other, layout units. */
export function layoutTravel(from: MovingLayout, to: MovingLayout): number {
  let farthest = 0
  for (const [id, point] of to.layout.points) {
    const old = from.layout.points.get(id)
    if (old) farthest = Math.max(farthest, Math.hypot(point.x - old.x, point.y - old.y))
  }
  return farthest
}
