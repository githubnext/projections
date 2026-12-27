// Relationships a labelled arrow would have drawn as one, drawn apart again when its label has no room: each into a port
// of its own, as they would be laid out had they never been merged.
import type {EdgeLabel} from '../../graph-canvas/edge-labels.js'
import {drawnEdge, edgeEnd} from '../../graph-canvas/edges.js'
import {crossedCards} from '../../surfaces.js'
import {obstacleOpacity} from '../../constants/react.js'
import {penultimate, positionTolerance} from '../../constants.js'
import {cardBorderOutset, type BorderWidths} from '../../border.js'
import {spreadPorts} from '../../routes/ports.js'
import {carrySquare, squareRoute} from '../../routes/square.js'
import {compareIds} from '../../layout/model.js'
import type {TransitionBlock, TransitionNode} from '../../graph-transition.js'
import type {DrawnLink} from './graph-link.js'

/** What `separateFallbacks` reads of the canvas. */
export interface FallbackContext {
  nodes: readonly TransitionNode[]
  nodeById: ReadonlyMap<string, TransitionNode>
  blockOf: ReadonlyMap<string, TransitionBlock>
  borders: BorderWidths
}

/**
 * The links drawn, with the relationships of each label that fell back to their own arrows (`fallen`) that the layout
 * brought into one port for the arrow they were to be drawn as (`mergeGroups`) moved apart: each into its own port,
 * spread across the card's face about that port as the kit spreads a face's ports (`spreadPorts`), in the order of
 * their keys, each route carried there square (`carrySquare`). So neither covers the other, and each is seen and
 * inspected on its own. Routes that already end apart are left as they are.
 */
export function separateFallbacks(links: readonly DrawnLink[], fallen: readonly EdgeLabel[], context: FallbackContext): DrawnLink[] {
  const moved = new Map<string, DrawnLink>()
  for (const label of fallen) {
    const members = new Set(label.members)
    const group = links
      .filter(link => members.has(link.edge.key) && link.mergedInto === undefined)
      .toSorted((a, b) => compareIds(a.edge.key, b.edge.key))
    const end = group[0]?.edge.points.at(-1)
    const shared = (link: DrawnLink) => {
      const last = link.edge.points.at(-1)
      return !!end && !!last && Math.hypot(last.x - end.x, last.y - end.y) <= positionTolerance
    }
    if (group.length < 2 || !group.every(shared)) continue
    for (const [index, link] of group.entries()) {
      const apart = apartLink(link, index, group.length, context)
      if (apart) moved.set(link.edge.key, apart)
    }
  }
  return moved.size ? links.map(link => moved.get(link.edge.key) ?? link) : [...links]
}

/** One of `count` links that share a port, carried to the `index`th of the ports spread about it. */
function apartLink(link: DrawnLink, index: number, count: number, context: FallbackContext): DrawnLink | undefined {
  const square = squareRoute(link.edge.points)
  const from = context.nodeById.get(link.edge.fromId),
    to = context.nodeById.get(link.edge.toId)
  const [before, last] = [square?.corners.at(penultimate), square?.corners.at(-1)]
  if (!square || !from || !to || !before || !last) return undefined
  // Its last run enters the face: across it (a vertical run into a top or bottom face) the ports spread along x.
  const intoRow = Math.abs(last.x - before.x) < Math.abs(last.y - before.y)
  const offset = spreadPorts(count, intoRow ? to.width : to.height)[index] ?? 0
  const points = carrySquare(square, {x: 0, y: 0}, intoRow ? {x: offset, y: 0} : {x: 0, y: offset})
  const ends = [edgeEnd(from, context.blockOf.get(from.id)), edgeEnd(to, context.blockOf.get(to.id))] as const
  const obstacles = context.nodes.filter(node => !node.group && node.opacity > obstacleOpacity)
  return {
    ...link,
    edge: {...link.edge, points},
    arrow: drawnEdge({points}, ...ends, cardBorderOutset(context.borders)),
    crosses: crossedCards(points, obstacles, [from.id, to.id]),
  }
}
