// Relationships a labelled arrow would have drawn as one, drawn apart again when its label has no room: each into a port
// of its own, as they would be laid out had they never been merged.
import type {EdgeLabel} from '../../graph-canvas/edge-labels.js'
import {drawnEdge, edgeEnd} from '../../graph-canvas/edges.js'
import {crossedCards} from '../../surfaces.js'
import {obstacleOpacity} from '../../constants/react.js'
import {penultimate, positionTolerance} from '../../constants.js'
import {cardBorderOutset, type BorderWidths} from '../../border.js'
import {portInset, spreadPorts} from '../../routes/ports.js'
import {carrySquare, squareRoute} from '../../routes/square.js'
import {compareIds} from '../../layout/model.js'
import type {TransitionBlock, TransitionNode} from '../../graph-transition.js'
import type {Point} from '../../edge-arrows.js'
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
 * brought into one port for the arrow they were to be drawn as (`mergeGroups`) moved apart: each toward a port of its
 * own, spread across the card's face about where they meet as the kit spreads a face's ports (`spreadPorts`), kept
 * inside the face, in the order of their keys, each route carried there square (`carrySquare`). So neither covers the
 * other, and each is seen and inspected on its own. How far they move grows as their ends close, from none where they
 * are already a spread apart to all the way where they meet, so routes that converge in a move part without a jump.
 */
export function separateFallbacks(links: readonly DrawnLink[], fallen: readonly EdgeLabel[], context: FallbackContext): DrawnLink[] {
  const moved = new Map<string, DrawnLink>()
  for (const label of fallen) {
    const members = new Set(label.members)
    const group = links
      .filter(link => members.has(link.edge.key) && link.mergedInto === undefined)
      .toSorted((a, b) => compareIds(a.edge.key, b.edge.key))
    for (const apart of apartGroup(group, context)) moved.set(apart.edge.key, apart)
  }
  return moved.size ? links.map(link => moved.get(link.edge.key) ?? link) : [...links]
}

/**
 * A fallen label's links into one card face, each moved toward its own port (see `separateFallbacks`): always in their
 * keys' order, never in the order their ends happen to lie, so the assignment never flips as ends pass each other and
 * nothing jumps (two converging from the other side cross over, continuously, as they part). And only as far as the
 * least present of them is drawn, so an arrow whose partner arrives or leaves moves with it rather than at once.
 */
function apartGroup(keyed: readonly DrawnLink[], context: FallbackContext): DrawnLink[] {
  const to = context.nodeById.get(keyed[0]?.edge.toId ?? '')
  const located = keyed.flatMap(link => {
    const end = faceEnd(link)
    return end ? [{link, end}] : []
  })
  const first = located[0]?.end
  if (keyed.length < 2 || located.length < keyed.length || !to || !first) return []
  // Ends on one face: entering it the same way, level with each other across it.
  if (located.some(({end}) => end.intoRow !== first.intoRow || Math.abs(end.across - first.across) > positionTolerance)) return []
  const group = located
  const length = first.intoRow ? to.width : to.height
  const offsets = spreadPorts(group.length, length)
  const range = (offsets.at(-1) ?? 0) - (offsets[0] ?? 0)
  const along = group.map(({end}) => end.along)
  const presence = Math.max(0, Math.min(1, ...group.map(({link}) => link.edge.opacity)))
  const weight = range > 0 ? presence * Math.max(0, 1 - (Math.max(...along) - Math.min(...along)) / range) : 0
  if (weight <= 0) return []
  const middle = along.reduce((sum, value) => sum + value, 0) / along.length
  // Inside the face, `portInset` from its ends: the spread shifted back from whichever end it would pass.
  const centre = first.intoRow ? to.x : to.y
  const [low, high] = [centre - length / 2 + portInset, centre + length / 2 - portInset]
  const targets = offsets.map(offset => middle + offset)
  const back = Math.max(0, low - (targets[0] ?? low)) - Math.max(0, (targets.at(-1) ?? high) - high)
  return group.flatMap(({link, end}, index) => {
    const target = targets[index]
    if (target === undefined) return []
    const shift = (target + back - end.along) * weight
    return [carried(link, end, first.intoRow ? {x: shift, y: 0} : {x: 0, y: shift}, context)]
  })
}

/** Where a square route ends on its card's face: whether its last run enters across a row (a top or bottom face). */
function faceEnd(link: DrawnLink) {
  const square = squareRoute(link.edge.points)
  const [before, last] = [square?.corners.at(penultimate), square?.corners.at(-1)]
  if (!square || !before || !last) return undefined
  const intoRow = Math.abs(last.x - before.x) < Math.abs(last.y - before.y)
  return {square, intoRow, along: intoRow ? last.x : last.y, across: intoRow ? last.y : last.x}
}

/** A link's route carried `shift` at its target end, square, with its arrow and the cards it crosses drawn again. */
function carried(link: DrawnLink, end: NonNullable<ReturnType<typeof faceEnd>>, shift: Point, context: FallbackContext): DrawnLink {
  const from = context.nodeById.get(link.edge.fromId),
    to = context.nodeById.get(link.edge.toId)
  if (!from || !to) return link
  const points = carrySquare(end.square, {x: 0, y: 0}, shift)
  const ends = [edgeEnd(from, context.blockOf.get(from.id)), edgeEnd(to, context.blockOf.get(to.id))] as const
  const obstacles = context.nodes.filter(node => !node.group && node.opacity > obstacleOpacity)
  return {
    ...link,
    edge: {...link.edge, points},
    arrow: drawnEdge({points}, ...ends, cardBorderOutset(context.borders)),
    crosses: crossedCards(points, obstacles, [from.id, to.id]),
  }
}
