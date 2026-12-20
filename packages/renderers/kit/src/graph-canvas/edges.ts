// Cards' boxes and relationships as drawn at their current presence.
import {cardBorderOutset} from '../border.js'
import type {ArrowBox, Point} from '../edge-arrows.js'
import type {TransitionBlock, TransitionEdge, TransitionNode} from '../graph-transition.js'
import {arrowEnding, splinePath, type Spline} from '../splines.js'
import {followEndpoints} from '../follow-endpoints.js'
import {squareRoute} from '../routes/square.js'
import {leadInPoints, presenceScale} from '../constants.js'

/** A card's box at its current presence: entering and leaving cards scale from 90%. */
export function cardBox(node: Pick<TransitionNode, 'x' | 'y' | 'width' | 'height' | 'opacity'>): ArrowBox {
  const scale = presenceScale.least + node.opacity * presenceScale.growth
  return {
    x: node.x - (node.width / 2) * scale,
    y: node.y - (node.height / 2) * scale,
    width: node.width * scale,
    height: node.height * scale,
  }
}

/**
 * Where a relationship of a block's card ends (see `GraphLayout.blocks`): on the block's tray, which fades but never
 * scales as an arriving card does (`cardBox`); any other ends on its card.
 */
export function edgeEnd(node: TransitionNode, block: TransitionBlock | undefined): TransitionNode {
  return block ? {...node, x: block.x, y: block.y, width: block.width, height: block.height, opacity: 1} : node
}

/**
 * A relationship as drawn: its route with each end on its card's face at the
 * card's current scale, and the kit's arrowhead (see `arrowHead`) with its tip
 * on the target card's face, the shaft running straight into the middle of
 * its base.
 */
export function drawnEdge(
  edge: Pick<TransitionEdge, 'points'>,
  from: TransitionNode,
  to: TransitionNode,
  outset = cardBorderOutset(),
): {d: string; shaft: Spline; start: Point; tip: Point; base: Point; head: string; direction: Point} {
  // Entering and leaving cards scale about their centre; the route's ends (and their tangents) follow the faces.
  const shiftOf = (point: Point | undefined, node: TransitionNode): Point => {
    const scale = presenceScale.least + node.opacity * presenceScale.growth
    return point ? {x: (node.x - point.x) * (1 - scale), y: (node.y - point.y) * (1 - scale)} : {x: 0, y: 0}
  }
  const points = squareRoute(edge.points)
    ? // A square route is carried run by run (`followEndpoints`), so its ends' runs stay square to the page.
      followEndpoints(edge.points, shiftOf(edge.points[0], from), shiftOf(edge.points.at(-1), to))
    : followedEnds(edge.points, from, to, shiftOf)
  const {shaft, tip, base, head, direction} = arrowEnding(points, cardBox(to), outset)
  const [start = base] = shaft
  return {d: splinePath(shaft), shaft, start, tip, base, head, direction}
}

/**
 * A route with its ends moved as their cards scale (`shift`): its start and first handle with the source, and the
 * arrowhead's straight lead-in (the last segment) and the handle before it with the target, so that run stays straight.
 */
function followedEnds(
  route: Spline,
  from: TransitionNode,
  to: TransitionNode,
  shift: (point: Point | undefined, node: TransitionNode) => Point,
): Spline {
  const points = [...route]
  const move = (indices: readonly number[], by: Point) => {
    for (const at of indices) {
      const point = points[at]
      if (point) points[at] = {x: point.x + by.x, y: point.y + by.y}
    }
  }
  const last = points.length - 1
  const [startShift, endShift] = [shift(points[0], from), shift(points[last], to)]
  move([0, 1], startShift)
  move(last >= leadInPoints ? Array.from({length: leadInPoints}, (_, back) => last - back) : [last, last - 1], endShift)
  return points
}

/** What `raisedEdges` reads from an edge: its key, its entity's ID and the cards at its ends. */
export interface OrderedEdge {
  /** Its stable key, which `hot` names. */
  key: string
  /** Its entity's ID, which the hovered and selected IDs name. */
  id: string
  /** The card it leaves. */
  fromId: string
  /** The card it reaches. */
  toId: string
}

/**
 * The edges drawn again over the others, in drawing order, so each is traced whole however many it runs beside: those
 * a ringed card at either end has, then the ringed ones (`ringed`: the hovered and selected IDs, a card's own and the
 * card's that a ringed part belongs to; or `hot`, by key, synthetic edges under the pointer or keyboard focus, which
 * the SDK doesn't ring). Only their artwork is drawn again: the edges themselves, and their hit targets, keep their
 * order, so keyboard focus moves through them in a stable order.
 */
export function raisedEdges<T>(
  items: readonly T[],
  edgeOf: (item: T) => OrderedEdge,
  ringed: readonly (string | null | undefined)[],
  hot: ReadonlySet<string> = new Set(),
): T[] {
  const ids = ringed.filter((id): id is string => typeof id === 'string')
  const rank = (item: T) => {
    const edge = edgeOf(item)
    if (hot.has(edge.key) || ids.includes(edge.id)) return 2
    return ids.some(id => id === edge.fromId || id === edge.toId) ? 1 : 0
  }
  return items.filter(item => rank(item) > 0).toSorted((a, b) => rank(a) - rank(b))
}
