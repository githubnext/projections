// Arrows a card can run straight along: the layered layout balances whole layers, which can leave a card's only arrow
// jogging for no reason.
import {lineSpline, sampleSpline, type GraphLayout, type LayoutEdge, type Point} from '@githubnext/projections-renderer-kit'
import type {Size} from './stage.js'

/** The least room kept between a card slid into line and its neighbours in the same row. */
const slideClearance = 24
/** The least room kept between a card slid into line and any other arrow. */
const routeClearance = 8

interface Box {
  left: number
  right: number
  top: number
  bottom: number
}

const boxAt = (point: Point, size: Size, pad = 0): Box => ({
  left: point.x - size.width / 2 - pad,
  right: point.x + size.width / 2 + pad,
  top: point.y - size.height / 2 - pad,
  bottom: point.y + size.height / 2 + pad,
})
const inside = (point: Point, box: Box) => point.x > box.left && point.x < box.right && point.y > box.top && point.y < box.bottom

/**
 * Whether a card can slide to `to` with its arrow drawn as `line`: clear of its row's cards, of every other arrow, and
 * the new arrow clear of every card but its two ends.
 */
function clear(
  layout: {points: ReadonlyMap<string, Point>; routes: ReadonlyMap<string, Point[]>},
  sizes: ReadonlyMap<string, Size>,
  card: {id: string; to: Point; size: Size; edge: LayoutEdge; line: Point[]},
): boolean {
  const slid = boxAt(card.to, card.size)
  const crowded = [...layout.points].some(([id, point]) => {
    const size = sizes.get(id)
    if (id === card.id || !size) return false
    const other = boxAt(point, size)
    const row = other.top < slid.bottom && other.bottom > slid.top
    return row && other.left < slid.right + slideClearance && other.right > slid.left - slideClearance
  })
  if (crowded) return false
  const padded = boxAt(card.to, card.size, routeClearance)
  for (const [id, route] of layout.routes) {
    if (id !== card.edge.id && sampleSpline(route).some(point => inside(point, padded))) return false
  }
  const line = sampleSpline(card.line)
  return ![...layout.points].some(([id, point]) => {
    const size = sizes.get(id)
    if (id === card.edge.from || id === card.edge.to || !size) return false
    return line.some(sample => inside(sample, boxAt(point, size)))
  })
}

/**
 * The layout with each card that has a single arrow (the triggers card, or a job one other job needs and nothing
 * else) slid sideways into line with the card at that arrow's other end, so the arrow runs straight, wherever the card
 * still clears its neighbours in its row and every other arrow, its new arrow crosses no other card, and it stays inside
 * the drawing. The layered layout places cards to balance
 * whole layers, which can leave such an arrow jogging for no reason. The layout is shared, so this returns a copy.
 */
export function straighten(layout: GraphLayout, edges: readonly LayoutEdge[], sizes: ReadonlyMap<string, Size>): GraphLayout {
  const degree = new Map<string, number>()
  for (const edge of edges) for (const id of [edge.from, edge.to]) degree.set(id, (degree.get(id) ?? 0) + 1)
  const points = new Map(layout.points)
  const routes = new Map(layout.routes)
  // From the top of the drawing down, so a card slid into line is where the cards below it line up with.
  const top = (edge: LayoutEdge) => layout.points.get(edge.from)?.y ?? 0
  for (const edge of edges.toSorted((a, b) => top(a) - top(b))) {
    if (layout.shared.has(edge.id)) continue
    const route = routes.get(edge.id)
    const start = route?.[0],
      end = route?.at(-1)
    if (!start || !end || start === end) continue
    // Slide whichever end has only this arrow: the start's first, as it is the higher.
    const lone = degree.get(edge.from) === 1 ? edge.from : degree.get(edge.to) === 1 ? edge.to : undefined
    if (lone === undefined) continue
    const shift = lone === edge.from ? end.x - start.x : start.x - end.x
    if (Math.abs(shift) < 0.5) continue
    const point = points.get(lone),
      size = sizes.get(lone)
    if (!point || !size) continue
    const to = {x: point.x + shift, y: point.y}
    const box = boxAt(to, size)
    if (box.left < 0 || box.right > layout.width) continue
    const line = lineSpline(
      lone === edge.from ? {x: start.x + shift, y: start.y} : start,
      lone === edge.to ? {x: end.x + shift, y: end.y} : end,
    )
    if (!clear({points, routes}, sizes, {id: lone, to, size, edge, line})) continue
    points.set(lone, to)
    routes.set(edge.id, line)
  }
  return {...layout, points, routes}
}
