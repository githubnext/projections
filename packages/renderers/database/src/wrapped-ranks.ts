// Wrapped ranks: a schema too large for ranked columns or a stack at the frame's width, as a grid of ranked columns.
import {cardHeight, orderRanks, rowGeometry} from './geometry.js'
import {schemaMetrics, type SchemaLink, type SchemaModel} from './schema.js'
import type {TextSizer} from './text.js'

/**
 * The proportions, width to height, a wrapped schema aims for: a desktop stage's (16:10), so fitting the whole schema
 * to such a stage draws it as large as the stage allows in both directions, and a snapshot of it is about a screen's
 * shape rather than a strip.
 */
export const wrappedAspect = 16 / 10

/** One rank's cards, in order, with their heights. */
type RankCards = readonly {id: string; height: number}[]

/** Each rank's cards cut into columns at most `height` tall: a card that would overflow one starts the next. */
function wrap(ranks: readonly RankCards[], height: number): string[][] {
  const columns: string[][] = []
  for (const rank of ranks) {
    let column: string[] = []
    let used = 0
    for (const card of rank) {
      if (column.length && used + card.height > height) {
        columns.push(column)
        column = []
        used = 0
      }
      column.push(card.id)
      used += card.height + schemaMetrics.tableGap
    }
    if (column.length) columns.push(column)
  }
  return columns
}

/** Width over height of ranks wrapped at `height`: its columns side by side, as tall as its tallest. */
function aspectAt(ranks: readonly RankCards[], height: number, cardWidth: number): number {
  const {rankGap, tableGap} = schemaMetrics
  const columns = wrap(ranks, height)
  const heights = new Map(ranks.flat().map(card => [card.id, card.height]))
  const tallest = Math.max(...columns.map(column => column.reduce((sum, id) => sum + (heights.get(id) ?? 0) + tableGap, -tableGap)))
  return (columns.length * (cardWidth + rankGap) - rankGap) / tallest
}

/**
 * Each table's column in wrapped ranks: ranked columns (`layerDepths`, referenced tables on the left) whose tall ranks
 * wrap. Each rank's cards, in the order ranked columns give them (`orderRanks`), fill columns of one shared height, and
 * a rank taller than that continues in the next column, so ranks keep their order from left to right and every link
 * still runs between columns. The shared height is the one whose grid comes nearest `wrappedAspect`, and never less
 * than the tallest card; ranks already that wide don't wrap. Cards are as tall as the tallest version any stage shows.
 */
export function wrapRanks(
  models: readonly SchemaModel[],
  depth: ReadonlyMap<string, number>,
  cardWidth: number,
  sizer: TextSizer,
): Map<string, number> {
  const heights = new Map<string, number>()
  const links = new Map<string, SchemaLink>()
  for (const model of models) {
    const geometry = rowGeometry(model, cardWidth, sizer)
    for (const table of model.tables) heights.set(table, Math.max(heights.get(table) ?? 0, cardHeight(model, table, geometry)))
    for (const link of model.links) links.set(link.key, link)
  }
  const tables = [...heights.keys()]
  const ranks: RankCards[] = orderRanks({tables, rank: new Map(depth), links: [...links.values()]}).map(rank =>
    rank.map(id => ({id, height: heights.get(id) ?? 0})),
  )
  const stacked = (rank: RankCards) => rank.reduce((sum, card) => sum + card.height + schemaMetrics.tableGap, -schemaMetrics.tableGap)
  // Between the tallest card (the most columns) and the tallest rank (no wrapping), the grid narrows as its height grows.
  let low = Math.max(0, ...heights.values())
  let high = Math.max(low, ...ranks.map(stacked))
  if (aspectAt(ranks, high, cardWidth) < wrappedAspect) {
    // The bisection's precision, in CSS px: far finer than a card, so the grid it settles on is the nearest one.
    const precision = 1
    while (high - low > precision) {
      const middle = (low + high) / 2
      if (aspectAt(ranks, middle, cardWidth) > wrappedAspect) low = middle
      else high = middle
    }
    const nearer = Math.abs(aspectAt(ranks, low, cardWidth) - wrappedAspect) < Math.abs(aspectAt(ranks, high, cardWidth) - wrappedAspect)
    high = nearer ? low : high
  }
  return new Map(wrap(ranks, high).flatMap((column, index) => column.map(id => [id, index] as const)))
}
