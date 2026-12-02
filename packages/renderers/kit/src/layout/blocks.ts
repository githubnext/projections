// Sibling blocks: many cards with the same relationships, wrapped into one grid that ELK lays out as a single node.
import type {Point} from '../edge-arrows.js'
import {cardHeight, cardWidth, compareIds, type LayoutEdge, type LayoutNode} from './model.js'

/** The fewest siblings wrapped into a block: fewer stand in their layer's row, as wide as a few cards. */
export const blockMinimum = 6
/** Space between the cards in a block, and between them and its edge. */
export const blockGap = 16
/** A block's padding round its cards: room for its caption above them. */
export const blockPadding = {top: 40, side: 16, bottom: 16}
/** How much wider than deep (across the layers, then along them) a block's grid aims to be. */
const blockAspect = 3

/** A laid-out block: its centre and size, like a card's, and its cards in reading order. */
export interface LayoutBlock extends Point {
  width: number
  height: number
  members: readonly string[]
}

/**
 * The relationships a card has, as one key: each source and target with the relationship's kind and how it is drawn
 * (`LayoutEdge.bundle`), so a block's routes, drawn as one, never hide a route drawn differently.
 */
function signatures(cards: ReadonlySet<string>, edges: readonly LayoutEdge[]): Map<string, string> {
  const ends = new Map<string, string[]>()
  const add = (id: string, end: string) => {
    if (!cards.has(id)) return
    const list = ends.get(id) ?? []
    list.push(end)
    ends.set(id, list)
  }
  for (const edge of edges) {
    const how = `${edge.kind}\u0000${edge.bundle ?? ''}`
    add(edge.from, `>${edge.to}\u0000${how}`)
    add(edge.to, `<${edge.from}\u0000${how}`)
  }
  return new Map([...ends].map(([id, list]) => [id, JSON.stringify(list.toSorted(compareIds))]))
}

function groupBy(ids: readonly string[], key: (id: string) => string): Map<string, string[]> {
  const result = new Map<string, string[]>()
  for (const id of ids) {
    const list = result.get(key(id)) ?? []
    list.push(id)
    result.set(key(id), list)
  }
  return result
}

/** A short, stable ID for a block, from the relationships its cards share. */
function blockId(signature: string): string {
  let hash = 0x811c9dc5
  for (let index = 0; index < signature.length; index++) hash = Math.imul(hash ^ signature.charCodeAt(index), 0x01000193)
  return `pk-block:${(hash >>> 0).toString(36)}`
}

/**
 * Sibling blocks among `cards`: `blockMinimum` or more that share every relationship (the same sources and targets,
 * kinds and bundles), by block ID, each in `order`. With `given` (a reference layout's
 * blocks), only cards one block held are blocked together, under its ID and in its order, two or more of them, so a
 * transition's steps keep their union's blocks rather than wrapping a different set.
 */
export function siblingBlocks(
  cards: ReadonlySet<string>,
  edges: readonly LayoutEdge[],
  order: (a: string, b: string) => number,
  given?: ReadonlyMap<string, readonly string[]>,
): Map<string, string[]> {
  const keys = signatures(cards, edges)
  const blocks = new Map<string, string[]>()
  if (given) {
    for (const [id, members] of given) {
      const present = members.filter(member => keys.has(member))
      const bySignature = groupBy(present, member => keys.get(member)!)
      const largest = [...bySignature.values()].toSorted((a, b) => b.length - a.length)[0]
      if (largest && largest.length >= 2) blocks.set(id, largest)
    }
    return blocks
  }
  const bySignature = groupBy(
    [...cards].filter(id => keys.has(id)),
    id => keys.get(id)!,
  )
  for (const [signature, members] of bySignature) {
    if (members.length >= blockMinimum) blocks.set(blockId(signature), members.toSorted(order))
  }
  return blocks
}

/**
 * How a block of `count` cards wraps: `across` cards in each line (along the layer), `along` lines of them. Lines are
 * about `blockAspect` times as long across the layers as the block is deep, and as full as they can be.
 */
export function blockGrid(count: number, breadth: number, depth: number): {across: number; along: number} {
  const wanted = Math.min(count, Math.max(1, Math.ceil(Math.sqrt((blockAspect * count * depth) / breadth))))
  const along = Math.ceil(count / wanted)
  return {across: Math.ceil(count / along), along}
}

/** A card's size, as laid out. */
const sizeOf = (node: LayoutNode) => ({width: node.width ?? cardWidth, height: node.height ?? cardHeight(node.kind)})

/** A block's cards relative to its footprint's top-left corner, and the footprint's size. */
export interface BlockArrangement {
  offsets: Map<string, {x: number; y: number; width: number; height: number}>
  width: number
  height: number
  /** How far the tray reaches past the footprint on either side across the layers (into the columns' gaps on a grid). */
  overhang: number
}

/**
 * Where a block's cards go, in reading order (line by line, each line from its start), and the block's footprint. Each
 * line is as deep as its deepest card. With `pitch` (a grid's, see `columnGrid`), cards start a pitch apart across the
 * layers, on the grid's columns, and the footprint is as broad as the columns they take: the tray's sides reach past it
 * into the gaps between columns. Otherwise they start `blockGap` apart inside the tray's padding.
 */
export function blockArrangement(members: readonly LayoutNode[], direction: 'DOWN' | 'RIGHT', pitch?: number): BlockArrangement {
  const sizes = members.map(sizeOf)
  const breadthOf = (size: {width: number; height: number}) => (direction === 'DOWN' ? size.width : size.height)
  const depthOf = (size: {width: number; height: number}) => (direction === 'DOWN' ? size.height : size.width)
  const breadth = Math.max(...sizes.map(breadthOf))
  const {across} = blockGrid(members.length, breadth, Math.max(...sizes.map(depthOf)))
  const lines: number[] = []
  members.forEach((_, index) => {
    const line = Math.floor(index / across)
    lines[line] = Math.max(lines[line] ?? 0, depthOf(sizes[index]!))
  })
  const [before, after] = direction === 'DOWN' ? [blockPadding.top, blockPadding.bottom] : [blockPadding.side, blockPadding.side]
  // Across the layers: the caption's side first (the left top to bottom, the top left to right).
  const [start, end] = direction === 'DOWN' ? [blockPadding.side, blockPadding.side] : [blockPadding.top, blockPadding.bottom]
  const step = pitch ?? breadth + blockGap
  const inset = pitch === undefined ? start : 0
  const offsets = new Map<string, {x: number; y: number; width: number; height: number}>()
  let alongAt = before
  lines.forEach((depth, line) => {
    for (let column = 0; column < across; column++) {
      const index = line * across + column
      const member = members[index]
      if (!member) break
      const acrossAt = inset + column * step
      offsets.set(member.id, direction === 'DOWN' ? {x: acrossAt, y: alongAt, ...sizes[index]!} : {x: alongAt, y: acrossAt, ...sizes[index]!})
    }
    alongAt += depth + blockGap
  })
  const alongExtent = alongAt - blockGap + after
  const acrossExtent = inset + (across - 1) * step + breadth + (pitch === undefined ? end : 0)
  return {
    offsets,
    ...(direction === 'DOWN' ? {width: acrossExtent, height: alongExtent} : {width: alongExtent, height: acrossExtent}),
    overhang: pitch === undefined ? 0 : blockPadding.side,
  }
}
