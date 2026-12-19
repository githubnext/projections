// A switch between the Changes scope and All, moved: each circle from where the old scope's packing put it to where the
// new one does, the view with them, and the circles only the new packing draws fading in, on the kit's view change
// clock (`useScopeMorph`).
import {arrivalPresence} from '@githubnext/projections-renderer-kit'
import type {Circle} from './transition.js'

/** What a packing draws: its circles and the part of the plane in view, with how large it is drawn. */
export interface PackingView {
  /** The circles, parents before children. */
  circles: Circle[]
  /** The part of the plane in view (its `viewBox`), and how large it is drawn. */
  view: {x: number; y: number; width: number; height: number; scale: number}
}

const mixed = (a: number, b: number, mix: number) => a + (b - a) * mix

/** Where a circle is within its folder: its centre's offset and its radius, as shares of the folder's radius. */
interface Within {
  x: number
  y: number
  r: number
}

const within = (circle: Circle, folder: Circle): Within => ({
  x: (circle.x - folder.x) / folder.r,
  y: (circle.y - folder.y) / folder.r,
  r: circle.r / folder.r,
})

const placed = (where: Within, folder: Circle) => ({
  x: folder.x + where.x * folder.r,
  y: folder.y + where.y * folder.r,
  r: where.r * folder.r,
})

/**
 * The frame `mix` (0 to 1) of the way from `from` to `to`: a circle both draw moves and resizes between them, one only
 * `to` draws opens its room where it goes and fades in (`arrivalPresence`), and the view moves between theirs. A circle
 * in a folder moves within it, where it sits in the folder moving from one packing's to the other's as the folder
 * itself moves and grows, and one arriving opens in the folder as drawn: so each stays inside its folder throughout.
 * Siblings that swap places pass over each other on the way, as cards do in the other renderers' moves.
 */
export function morphPacking(from: PackingView, to: PackingView, mix: number): PackingView {
  const was = new Map(from.circles.map(circle => [circle.id, circle]))
  const now = new Map(to.circles.map(circle => [circle.id, circle]))
  // Parents before children, so a circle's folder is drawn before it.
  const drawn = new Map<string, Circle>()
  const circles = to.circles.map(circle => {
    const old = was.get(circle.id)
    const folder =
      circle.parent === undefined ? undefined : {was: was.get(circle.parent), now: now.get(circle.parent), drawn: drawn.get(circle.parent)}
    const opacity = old ? mixed(old.opacity, circle.opacity, mix) : circle.opacity * arrivalPresence(mix, false)
    let place = old
      ? {x: mixed(old.x, circle.x, mix), y: mixed(old.y, circle.y, mix), r: mixed(old.r, circle.r, mix)}
      : {x: circle.x, y: circle.y, r: circle.r * mix}
    // A circle whose folder is new to this packing moves on its own, as it was drawn outside it.
    const stays = old === undefined || (folder?.was !== undefined && folder.was.r > 0)
    if (folder?.now && folder.drawn && folder.now.r > 0 && stays) {
      const end = within(circle, folder.now)
      const start = old && folder.was ? within(old, folder.was) : {...end, r: 0}
      place = placed({x: mixed(start.x, end.x, mix), y: mixed(start.y, end.y, mix), r: mixed(start.r, end.r, mix)}, folder.drawn)
    }
    const moved = {...circle, ...place, opacity}
    drawn.set(circle.id, moved)
    return moved
  })
  const [a, b] = [from.view, to.view]
  // Drawn as wide as the stage is, between the two: its scale is that width over the part of the plane in view.
  const width = mixed(a.width, b.width, mix)
  const drawnWidth = mixed(a.width * a.scale, b.width * b.scale, mix)
  const view = {
    x: mixed(a.x, b.x, mix),
    y: mixed(a.y, b.y, mix),
    width,
    height: mixed(a.height, b.height, mix),
    scale: width > 0 ? drawnWidth / width : b.scale,
  }
  return {circles, view}
}

/** Where a circle's centre is drawn in a view, CSS px from the view's corner (before the stage's own fit). */
const onScreen = (circle: Circle, view: PackingView['view']) => ({x: (circle.x - view.x) * view.scale, y: (circle.y - view.y) * view.scale})

/**
 * How far the farthest circle both packings draw moves on screen from one view to the other, CSS px before the stage's
 * own fit: each view's origin and scale counted, so a circle the packings place alike still travels as the view moves.
 */
export function packingTravel(from: PackingView, to: PackingView): number {
  const was = new Map(from.circles.map(circle => [circle.id, circle]))
  let farthest = 0
  for (const circle of to.circles) {
    const old = was.get(circle.id)
    if (!old) continue
    const [start, end] = [onScreen(old, from.view), onScreen(circle, to.view)]
    farthest = Math.max(farthest, Math.hypot(end.x - start.x, end.y - start.y))
  }
  return farthest
}
