// The order a comparison's layout keeps: each layer's changed jobs first, at the top of a column or the left of a row.
import {isChanged, type GraphLayout, type Point} from '@githubnext/projections-renderer-kit'
import type {Entity} from '@githubnext/projections-schemas'
import type {EntityChange} from '@githubnext/projections-renderer-sdk/presentation'
import type {Size} from './stage.js'
import type {Orientation} from './direction.js'
import {transposedSizes} from './straighten.js'

/** `changesFirst` for a layout laid out left to right: each column's changed cards at its top. */
function changesFirstAcross(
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

/**
 * Hints that keep `layout`'s layers (columns of a layout of `orientation` `'horizontal'`, left to right, or rows of one
 * of `'vertical'`, top to bottom) and put each layer's changed cards first (above the rest in a column, left of them in
 * a row), each part in the order it had; or nothing when every layer already reads that way.
 */
export function changesFirst(
  layout: Pick<GraphLayout, 'points'>,
  rows: readonly EntityChange<Entity>[],
  sizes: ReadonlyMap<string, Size>,
  orientation: Orientation = 'horizontal',
): {hints: Map<string, Point>} | undefined {
  if (orientation === 'horizontal') return changesFirstAcross(layout, rows, sizes)
  // Top to bottom is left to right with its axes swapped.
  const flip = (point: Point): Point => ({x: point.y, y: point.x})
  const points = new Map([...layout.points].map(([id, point]) => [id, flip(point)]))
  const across = changesFirstAcross({points}, rows, transposedSizes(sizes))
  return across && {hints: new Map([...across.hints].map(([id, hint]) => [id, flip(hint)]))}
}
