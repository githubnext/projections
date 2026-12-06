// Wide layers wrapped into rows: a layer of more than `wrapAcross` columns laid out as a block of rows, in its order.
import type {ElkNode} from 'elkjs/lib/elk-api.js'
import type {Point} from '../edge-arrows.js'
import type {ElkInput} from './elk-input.js'
import {alignedEdgeLimit} from './placement.js'
import {columnGrid, columnSpan} from './grid.js'
import type {Box} from './unlinked.js'

/**
 * The most columns a row of a wrapped layer takes. Six is where a layer of alike cards already wraps into a block
 * (`blockMinimum`), and keeps a row of the kit's widest graph cards (`cardWidthRange`), a column gap apart, about 1,600
 * units wide. It is a count, not a width, so a card keeps its cell when the other revision's cards are a different width.
 */
export const wrapAcross = 6

/** Where a card of a wrapped layer sits in its block: its row (the first is 0) and its column from the block's start. */
export interface WrapCell {
  /** Its row: 0 for the first, top to bottom. */
  row: number
  /** Its first column, counted from the block's first column. */
  column: number
}

/** A wrapped layer's cells, before its block has a place on the grid. */
export interface WrapCells {
  /** Each card's cell, by card ID (a sibling block's by block ID). */
  cells: ReadonlyMap<string, WrapCell>
  /** The block's first column on the grid, once it has one (see `LayoutWrap.start`). */
  start?: number
}

/**
 * A layer wrapped into rows (see `GraphLayout.wraps`): the cell of each of its cards, by card ID (a sibling block's by
 * block ID), and where the block starts. Each row is a layer of its own, its cards in the layer's order from the
 * block's first column.
 */
export interface LayoutWrap extends WrapCells {
  /**
   * The block's first column, counted from the grid's first (see `GraphLayout.columnPitch`): a card in column `c` of
   * its row starts `start + c` columns along.
   */
  start: number
}

/**
 * The rows a layer of `spans` (each unit's columns, in order) wraps into, by index: as few as hold `wrapAcross` columns
 * each, about as full (22 cards in rows of 6, 6, 6 and 4; 7 in rows of 4 and 3). Units wider than a column that leave
 * evened rows short take rows as full as `wrapAcross` allows instead.
 */
export function wrapRows(spans: readonly number[]): number[][] {
  const total = spans.reduce((sum, span) => sum + span, 0)
  if (total <= wrapAcross) return [spans.map((_, index) => index)]
  const fill = (capacity: number) => {
    let row: number[] = []
    const rows = [row]
    let used = 0
    for (const [index, span] of spans.entries()) {
      if (used > 0 && used + span > capacity) {
        row = []
        rows.push(row)
        used = 0
      }
      row.push(index)
      used += span
    }
    return rows
  }
  const fewest = Math.ceil(total / wrapAcross)
  const even = fill(Math.ceil(total / fewest))
  return even.length > fewest ? fill(wrapAcross) : even
}

/**
 * Wraps the wide layers of an ELK result laid out top to bottom without boundaries: the order to place it in again,
 * each wrapped layer's rows a layer apart in its order and every later layer after them, and the wraps' cells; or
 * undefined when no layer is wider than `wrapAcross` columns. A card takes as many columns as it will on the grid the
 * layout snaps to (`columnGrid` and `columnSpan`, at `pitch` when given), so its cells are where it lands.
 */
export function wrapLayers(
  input: ElkInput,
  result: ElkNode,
  gap: number,
  pitch?: number,
): {order: Map<string, Point>; wraps: Map<string, WrapCells>} | undefined {
  const {direction, groups, byElk, placed, routedAs} = input
  // The largest graphs keep one row a layer, as they keep one placement run (see `alignedEdgeLimit`): routes between
  // the rows of their many wide layers would cost them many times what laying them out does now.
  const relationships = placed.length - new Set(routedAs.values()).size + routedAs.size
  if (direction !== 'DOWN' || groups.size || relationships > alignedEdgeLimit) return undefined
  const laid = (result.children ?? []).flatMap(child => {
    const id = byElk.get(child.id)
    return id === undefined ? [] : [{id, x: child.x ?? 0, y: child.y ?? 0, width: child.width ?? 0, height: child.height ?? 0}]
  })
  const boxes = new Map<string, Box>(
    (result.children ?? []).map(child => [
      child.id,
      {x: child.x ?? 0, y: child.y ?? 0, width: child.width ?? 0, height: child.height ?? 0},
    ]),
  )
  const grid = columnGrid(input, boxes, pitch)
  if (!grid) return undefined
  // As snapping counts them (see `snapToGrid`): a sibling block too, by its breadth as ELK laid it out.
  const span = (width: number) => columnSpan(grid, width)
  const layers: (typeof laid)[] = []
  for (const node of laid.toSorted((a, b) => a.y - b.y || a.x - b.x)) {
    const layer = layers.at(-1)
    if (layer && Math.abs((layer[0]?.y ?? NaN) - node.y) < 1) layer.push(node)
    else layers.push([node])
  }
  const order = new Map<string, Point>()
  const wraps = new Map<string, WrapCells>()
  let along = layers[0]?.[0]?.y ?? 0
  for (const layer of layers) {
    layer.sort((a, b) => a.x - b.x)
    const depth = Math.max(...layer.map(node => node.height))
    const rows = wrapRows(layer.map(node => span(node.width))).map(row => row.flatMap(index => layer[index] ?? []))
    if (rows.length > 1) {
      const cells = new Map<string, WrapCell>()
      for (const [row, members] of rows.entries()) {
        let column = 0
        for (const node of members) {
          cells.set(node.id, {row, column})
          column += span(node.width)
        }
      }
      wraps.set(`pk-wrap:${wraps.size}`, {cells})
    }
    // Each row its own layer: cards whose hinted extents overlap share one, and these are a gap apart.
    for (const members of rows) {
      for (const node of members) order.set(node.id, {x: node.x + node.width / 2, y: along + depth / 2})
      along += depth + gap
    }
  }
  return wraps.size ? {order, wraps} : undefined
}
