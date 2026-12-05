// The order a comparison's layout keeps: each column's changed jobs first, at its top.
import {isChanged, type GraphLayout, type Point} from '@githubnext/projections-renderer-kit'
import type {Entity} from '@githubnext/projections-schemas'
import type {EntityChange} from '@githubnext/projections-renderer-sdk/presentation'
import type {Size} from './stage.js'

/**
 * Hints that keep `layout`'s layers (columns, laid out left to right) and put each layer's changed cards above the
 * rest, each part in the order it had; or nothing when every layer already reads that way.
 */
export function changesFirst(
  layout: Pick<GraphLayout, 'points'>,
  rows: readonly EntityChange<Entity>[],
  sizes: ReadonlyMap<string, Size>,
): {hints: Map<string, Point>} | undefined {
  // Each card with where it sits: its middle down, and its extent across.
  const cards = rows
    .flatMap(row => {
      const point = layout.points.get(row.id)
      const width = sizes.get(row.id)?.width ?? 0
      return point ? [{id: row.id, y: point.y, left: point.x - width / 2, right: point.x + width / 2, changed: isChanged(row)}] : []
    })
    .toSorted((a, b) => a.left - b.left)
  // A layer: cards whose extents overlap, left to right.
  const layers: (typeof cards)[] = []
  for (const card of cards) {
    const layer = layers.at(-1)
    if (layer && card.left < Math.max(...layer.map(item => item.right))) layer.push(card)
    else layers.push([card])
  }
  let moved = false
  const hints = new Map<string, Point>()
  for (const layer of layers) {
    // One centre line per layer, where the layer was: the layout puts cards whose hinted centres meet on one layer,
    // whatever their widths, and the layers keep their own places apart.
    const x = (Math.min(...layer.map(card => card.left)) + Math.max(...layer.map(card => card.right))) / 2
    const placed = layer.toSorted((a, b) => a.y - b.y)
    const ordered = placed.toSorted((a, b) => Number(b.changed) - Number(a.changed))
    if (ordered.some((card, position) => card !== placed[position])) moved = true
    for (const [position, card] of ordered.entries()) hints.set(card.id, {x, y: position})
  }
  return moved ? {hints} : undefined
}
