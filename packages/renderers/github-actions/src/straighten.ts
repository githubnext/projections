// Arrows a card can run straight along: the layered layout balances whole layers, which can leave a card's only arrow
// jogging for no reason.
import {lineSpline, type GraphLayout, type LayoutEdge} from '@githubnext/projections-renderer-kit'
import type {Size} from './stage.js'

/** The least room kept between a card slid into line and its neighbours in the same row. */
const slideClearance = 24

/**
 * The layout with each card that has a single arrow (the triggers card, or a job one other job needs and nothing
 * else) slid sideways into line with the card at that arrow's other end, so the arrow runs straight, wherever the card
 * still clears its neighbours in its row and stays inside the drawing. The layered layout places cards to balance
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
    const left = point.x + shift - size.width / 2,
      right = point.x + shift + size.width / 2
    if (left < 0 || right > layout.width) continue
    const above = point.y - size.height / 2,
      below = point.y + size.height / 2
    const blocked = [...points].some(([id, other]) => {
      if (id === lone) return false
      const otherSize = sizes.get(id)
      if (!otherSize) return false
      const rows = other.y - otherSize.height / 2 < below && other.y + otherSize.height / 2 > above
      const columns = other.x - otherSize.width / 2 < right + slideClearance && other.x + otherSize.width / 2 > left - slideClearance
      return rows && columns
    })
    if (blocked) continue
    points.set(lone, {x: point.x + shift, y: point.y})
    const from = lone === edge.from ? {x: start.x + shift, y: start.y} : start
    const to = lone === edge.to ? {x: end.x + shift, y: end.y} : end
    routes.set(edge.id, lineSpline(from, to))
  }
  return {...layout, points, routes}
}
