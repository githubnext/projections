// The order a frame paints its cards in (decision 0114): the cards that stay first, then those in transit (`raised`),
// each group in the frame's own order, which holds for the whole move. A link to a card in transit is drawn with it.
import type {FrameLink, FrameTable} from './frame.js'

/** A frame's cards bottom first: those that stay, then those drawn on top while they move. */
export function paintOrder<T extends Pick<FrameTable, 'raised'>>(tables: readonly T[]): T[] {
  return [...tables.filter(table => table.raised !== true), ...tables.filter(table => table.raised === true)]
}

/** The cards drawn on top, by ID. */
export function raisedIds(tables: readonly (Pick<FrameTable, 'raised'> & {change: {id: string}})[]): ReadonlySet<string> {
  return new Set(tables.filter(table => table.raised === true).map(table => table.change.id))
}

/** Whether a link is drawn with a card in transit, over the cards that stay: it ends on one. */
export const carried = (link: Pick<FrameLink, 'dependent' | 'principal'>, raised: ReadonlySet<string>) =>
  raised.has(link.dependent) || raised.has(link.principal)

/** A frame's cards and links in its two layers: those that stay, and those in transit drawn over them. */
export function layered(frame: {tables: readonly FrameTable[]; links: readonly FrameLink[]}): {
  resting: {tables: FrameTable[]; links: FrameLink[]}
  transit: {tables: FrameTable[]; links: FrameLink[]}
} {
  const raised = raisedIds(frame.tables)
  return {
    resting: {
      tables: frame.tables.filter(table => !raised.has(table.change.id)),
      links: frame.links.filter(link => !carried(link, raised)),
    },
    transit: {tables: frame.tables.filter(table => raised.has(table.change.id)), links: frame.links.filter(link => carried(link, raised))},
  }
}
