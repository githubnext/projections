// The order a comparison's layout keeps: each layer's changed jobs first, and in a side-by-side pane the union's cells.
import {
  cardHeight,
  cardWidth,
  isChanged,
  layerGap,
  layoutGraph,
  type GraphLayout,
  type LayoutEdge,
  type LayoutNode,
  type Point,
} from '@githubnext/projections-renderer-kit'
import type {Entity} from '@githubnext/projections-schemas'
import type {EntityChange} from '@githubnext/projections-renderer-sdk/presentation'
import type {Size} from './stage.js'

/** What a layout keeps from a reference: its cards' order (`hints`), its blocks of alike cards and its wrapped layers. */
export interface Order {
  hints: Map<string, Point>
  blocks: Map<string, string[]>
  wraps?: GraphLayout['wraps']
}

/**
 * Hints that keep `layout`'s layers and put each layer's changed cards before the rest, each part in the order it had,
 * and its blocks of alike cards without the changed ones, which stand on their own; or nothing when every layer
 * already reads that way. A block moves as one, its cards in their order. A layer wrapped into rows (`GraphLayout.wraps`)
 * is narrow enough to show its changes as it is: its cards, and the blocks in it with all their cards, keep their
 * cells, which the hints and wraps keep.
 */
export function changesFirst(
  layout: Pick<GraphLayout, 'points' | 'blocks'> & Partial<Pick<GraphLayout, 'wraps'>>,
  rows: readonly EntityChange<Entity>[],
  sizes: Map<string, Size>,
): Order | undefined {
  const {moved, ...order} = layerOrder(layout, rows, sizes)
  return moved ? order : undefined
}

/** `changesFirst`'s order, and whether it differs from the layout's. */
function layerOrder(
  layout: Pick<GraphLayout, 'points' | 'blocks'> & Partial<Pick<GraphLayout, 'wraps'>>,
  rows: readonly EntityChange<Entity>[],
  sizes: Map<string, Size>,
): Order & {moved: boolean} {
  const changed = new Set(rows.filter(isChanged).map(row => row.id))
  const wrapped = new Set([...(layout.wraps?.values() ?? [])].flatMap(wrap => [...wrap.cells.keys()]))
  // A block in a wrapped layer keeps its changed cards: it holds their cells.
  const blocks = new Map(
    [...layout.blocks].map(([id, block]) => [
      id,
      wrapped.has(id) ? [...block.members] : block.members.filter(member => !changed.has(member)),
    ]),
  )
  const blocked = new Set([...blocks.values()].flat())
  // A changed card leaving its block reorders the layer.
  let moved = [...layout.blocks].some(([id, block]) => blocks.get(id)?.length !== block.members.length)
  // A card a block held keeps the block's place and its own place in the block's reading order, which its point loses
  // when the block wraps it to another line.
  const heldBy = new Map(
    [...layout.blocks.values()].flatMap(block => block.members.map((member, ordinal) => [member, {x: block.x, ordinal}] as const)),
  )
  // Each unit (a card, or a block's cards) with where it sits: its middle across, and its extent down.
  const units = [
    ...[...layout.blocks].map(([id, block]) => ({
      ids: blocks.get(id) ?? [],
      x: block.x,
      ordinal: 0,
      top: block.y - block.height / 2,
      bottom: block.y + block.height / 2,
      changed: false,
      wrapped: wrapped.has(id),
    })),
    ...rows.flatMap(row => {
      const point = layout.points.get(row.id)
      const height = sizes.get(row.id)?.height ?? 0
      const held = heldBy.get(row.id)
      return point && !blocked.has(row.id)
        ? [
            {
              ids: [row.id],
              x: held?.x ?? point.x,
              ordinal: held?.ordinal ?? 0,
              top: point.y - height / 2,
              bottom: point.y + height / 2,
              changed: changed.has(row.id),
              wrapped: wrapped.has(row.id),
            },
          ]
        : []
    }),
  ].toSorted((a, b) => a.top - b.top)
  // A layer: units whose extents overlap, top to bottom.
  const layers: (typeof units)[] = []
  for (const unit of units) {
    const layer = layers.at(-1)
    if (layer && unit.top < Math.max(...layer.map(item => item.bottom))) layer.push(unit)
    else layers.push([unit])
  }
  const hints = new Map<string, Point>()
  for (const layer of layers) {
    // One centre line per layer, where the layer was: the layout puts cards whose hinted centres meet on one layer,
    // whatever their heights, and the layers keep their own places apart.
    const y = (Math.min(...layer.map(unit => unit.top)) + Math.max(...layer.map(unit => unit.bottom))) / 2
    const placed = layer.toSorted((a, b) => a.x - b.x || a.ordinal - b.ordinal)
    // A row of a wrapped layer stays where it is, in its cells.
    if (layer.every(unit => unit.wrapped)) {
      for (const unit of placed) for (const [rank, id] of unit.ids.entries()) hints.set(id, {x: unit.x + rank / unit.ids.length / 2, y})
      continue
    }
    const ordered = placed.toSorted((a, b) => Number(b.changed) - Number(a.changed))
    if (ordered.some((unit, position) => unit !== placed[position])) moved = true
    for (const [position, unit] of ordered.entries()) {
      for (const [rank, id] of unit.ids.entries()) hints.set(id, {x: position + rank / unit.ids.length / 2, y})
    }
  }
  return {hints, blocks, ...((layout.wraps?.size ?? 0) > 0 ? {wraps: layout.wraps} : {}), moved}
}

/**
 * The order a side-by-side pane lays its revision out in, so that both panes keep the same cells: the comparison's
 * union (`union`, every job and need of either revision, as the diff reads them) laid out with every card the same
 * size, so each pane reads the same layers, order and wrapped cells whatever its own cards' sizes, then each layer's
 * changed jobs first (`changesFirst`). A pane's jobs (`sizes`) take that order, a layer apart at their own sizes, and
 * the union's wraps, so a job keeps its row and column when another leaves or arrives. Nothing when the union wraps no
 * layer: a pane then lays itself out on its own.
 */
export async function paneOrder(
  union: {nodes: readonly LayoutNode[]; edges: readonly LayoutEdge[]},
  rows: readonly EntityChange<Entity>[],
  sizes: ReadonlyMap<string, Size>,
): Promise<Order | undefined> {
  const size = {width: cardWidth, height: cardHeight('job')}
  const laid = await layoutGraph(
    union.nodes.map(node => ({id: node.id, kind: node.kind, ...size})),
    union.edges,
    {junctions: false},
  )
  if (!laid.wraps.size) return undefined
  const {hints, blocks, wraps} = layerOrder(laid, rows, new Map(union.nodes.map(node => [node.id, size])))
  // The pane's jobs, a layer per centre line of the union's, in its order, the layers far enough apart for its tallest.
  const present = [...hints].filter(([id]) => sizes.has(id))
  const lines = [...new Set(present.map(([, point]) => point.y))].toSorted((a, b) => a - b)
  const spacing = Math.max(0, ...[...sizes.values()].map(card => card.height)) + 2 * layerGap
  const ordered = new Map<string, Point>()
  for (const [index, line] of lines.entries()) {
    const layer = present.filter(([, point]) => point.y === line).toSorted(([, a], [, b]) => a.x - b.x)
    for (const [position, [id]] of layer.entries()) ordered.set(id, {x: position, y: index * spacing + spacing / 2})
  }
  return {
    hints: ordered,
    blocks: new Map([...blocks].map(([id, members]) => [id, members.filter(member => sizes.has(member))])),
    ...(wraps ? {wraps} : {}),
  }
}
