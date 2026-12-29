// Which cards a view change carries elsewhere, drawn over the rest (decision 0114), and which travel with a fold.
import type {GraphFrame} from '../../graph-transition.js'
import {movingCards} from '../../graph-canvas/view-change.js'

/**
 * The cards a move from `from` to `to` draws over the rest, bottom first (decision 0114): those it carries elsewhere
 * (`movingCards`), in the order `from` draws them, under those a move it replaces drew on top (`under`) and `from` still
 * draws, which stay on top in their order, a card the new view leaves out among them until it has faded. So a move
 * laid out again partway never changes which card is drawn over which.
 */
export function raisedCards(from: GraphFrame, to: GraphFrame, under: readonly string[]): readonly string[] {
  const drawn = new Set(from.nodes.map(node => node.id))
  const kept = under.filter(id => drawn.has(id))
  const still = new Set(kept)
  // Those it starts carrying, in the order they're drawn in now, so none passes another as it's raised.
  const carried = movingCards(from, to)
  const starting = from.nodes.map(node => node.id).filter(id => carried.has(id) && !still.has(id))
  return [...starting, ...kept]
}

/**
 * The cards a move from `from` to `to` opens out of a fold's card or folds into one (`folds`, see `morphFrames`):
 * drawn by one view only, they travel to or from the fold's place.
 */
export function foldTravelers(from: GraphFrame, to: GraphFrame, folds: ReadonlyMap<string, string>): ReadonlySet<string> {
  const before = new Set(from.nodes.map(node => node.id)),
    after = new Set(to.nodes.map(node => node.id))
  const travels = (id: string, side: ReadonlySet<string>, other: ReadonlySet<string>) => {
    const fold = folds.get(id)
    return !other.has(id) && fold !== undefined && side.has(fold)
  }
  return new Set([...[...after].filter(id => travels(id, before, before)), ...[...before].filter(id => travels(id, after, after))])
}

/**
 * One thing the graph draws among its cards, in paint order (`stackedLayers`): a relationship's line, the marks drawn
 * over the lines that stay (`marks`: raised lines, junctions and boundary headings), a card, or the heads and origins
 * of the relationships ending on the cards before it (`ends`, keyed by `key`).
 */
export type StackedLayer<N, L> =
  | {kind: 'link'; link: L}
  | {kind: 'marks'}
  | {kind: 'card'; node: N}
  | {kind: 'ends'; key: string; headed: readonly L[]; started: readonly L[]}

/**
 * The paint order of a graph's lines, cards and line ends while a view change carries `moving` cards elsewhere
 * (decision 0114). First what stays: the lines between cards that stay, the marks over them, those cards and their
 * lines' ends. Then each moving card in `cards` order (the order fixed for the move, see `morphFrames`), each with the
 * lines it is the topmost moving end of, then itself, then the heads and origins on it. So a moving card and its lines
 * pass over every card that stays and every moving card under it, and nothing on a card it covers is drawn over it.
 * At rest (`moving` empty) it is the order the graph has always drawn: lines, marks, cards, ends.
 */
export function stackedLayers<N extends {id: string}, L extends {edge: {fromId: string; toId: string}}>(
  cards: readonly N[],
  links: readonly L[],
  moving: ReadonlySet<string>,
): StackedLayer<N, L>[] {
  const rank = new Map(cards.filter(node => moving.has(node.id)).map((node, index) => [node.id, index]))
  const staying = (id: string) => !rank.has(id)
  // Each line by the moving card it is drawn with (the higher of its moving ends), the card its head is on and the card
  // its origin is on: bucketed once, as this runs on every frame of a move.
  const carried = new Map<string, L[]>(),
    headed = new Map<string, L[]>(),
    started = new Map<string, L[]>()
  const still: L[] = []
  const add = (buckets: Map<string, L[]>, id: string, link: L) => {
    const bucket = buckets.get(id)
    if (bucket) bucket.push(link)
    else buckets.set(id, [link])
  }
  for (const link of links) {
    const {fromId, toId} = link.edge
    const higher = (rank.get(fromId) ?? -1) >= (rank.get(toId) ?? -1) ? fromId : toId
    if (rank.has(higher)) add(carried, higher, link)
    else still.push(link)
    add(headed, toId, link)
    add(started, fromId, link)
  }
  const layers: StackedLayer<N, L>[] = [
    ...still.map(link => ({kind: 'link' as const, link})),
    {kind: 'marks'},
    ...cards.filter(node => staying(node.id)).map(node => ({kind: 'card' as const, node})),
    {
      kind: 'ends',
      key: 'still',
      headed: links.filter(link => staying(link.edge.toId)),
      started: links.filter(link => staying(link.edge.fromId)),
    },
  ]
  for (const node of cards.filter(card => rank.has(card.id))) {
    layers.push(
      ...(carried.get(node.id) ?? []).map(link => ({kind: 'link' as const, link})),
      {kind: 'card', node},
      {kind: 'ends', key: `card ${node.id}`, headed: headed.get(node.id) ?? [], started: started.get(node.id) ?? []},
    )
  }
  return layers
}
