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

/** A layout moving to another: the layout drawn, and how present each card and arrow only it draws is (0 to 1). */
export interface MovingLayout {
  layout: GraphLayout
  arriving: ReadonlyMap<string, number>
}

/** A layout at rest: everything it draws fully present. */
export const restingLayout = (layout: GraphLayout): MovingLayout => ({layout, arriving: new Map()})

const mixed = (a: number, b: number, mix: number) => a + (b - a) * mix

/** The cards an arrow joins, by its key. */
export type ArrowEnds = ReadonlyMap<string, {from: string; to: string}>

const still: Point = {x: 0, y: 0}

/**
 * The frame `mix` (0 to 1) of the way from `from` to `to`: a card both draw moves between its centres, an arrow both
 * draw morphs its route square, corner by corner (`morphRoute`), or is drawn again where it can't be, and a card only `to` draws stands where `to` puts it, fading in
 * (`arrivalPresence`); one `from` drew still fading in goes on from as present as it was. An arrow only `to` draws fades in too, its route carried with the cards it joins (`ends`) while
 * they move (`followEndpoints`), so it never hangs off a card still on its way. The rest of `to` (its size, its groups)
 * is drawn at once.
 */
export function morphLayout(from: MovingLayout, to: MovingLayout, mix: number, ends: ArrowEnds = new Map()): MovingLayout {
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
  // How far a card is drawn from where `to` puts it.
  const away = (id: string | undefined): Point => {
    const drawn = id === undefined ? undefined : points.get(id)
    const point = id === undefined ? undefined : now.points.get(id)
    return drawn && point ? {x: drawn.x - point.x, y: drawn.y - point.y} : still
  }
  // How far `point`, on the card `from` put at `id`, is drawn from there: at the same place on the card as drawn, at
  // `to`'s size (cards are drawn at their new size at once), so a route on its old course stays on the card's face.
  const fromWas = (id: string, point: Point | undefined): Point => {
    const [drawn, centre, size, sized] = [points.get(id), was.points.get(id), was.sizes.get(id), now.sizes.get(id)]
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
      // to top to bottom), whose card resizes (cards are drawn at their new size at once), or whose course another way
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
  return {layout: {...now, points, routes}, arriving}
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
