// A card and its links share one depth: where each relationship's line is drawn among the cards, and where it tucks
// under a card drawn between its two.
import type {Point} from '../edge-arrows.js'
import type {Spline} from '../splines.js'
import {cubicPoints, presenceScale, segmentPoints} from '../constants.js'
import {linkDepthSamples} from '../constants/link-depth.js'

/** A card as `linkDepths` reads it: its ID and its face, layout units, in the drawing's paint order. */
export interface DepthCard {
  id: string
  left: number
  top: number
  right: number
  bottom: number
}

/**
 * A card's face as drawn now, layout units: its box (`x` and `y` its center), scaled about its center as it fades in or
 * out, as the kit's canvas draws a card (`presenceScale`), and `outset` wider each side (its border's outer edge, say).
 */
export function drawnFace(node: {id: string; x: number; y: number; width: number; height: number; opacity: number}, outset = 0): DepthCard {
  const scale = presenceScale.least + node.opacity * presenceScale.growth
  const [halfWidth, halfHeight] = [(node.width * scale) / 2 + outset, (node.height * scale) / 2 + outset]
  return {id: node.id, left: node.x - halfWidth, top: node.y - halfHeight, right: node.x + halfWidth, bottom: node.y + halfHeight}
}

/** A relationship as `linkDepths` reads it: its two cards and its line as drawn, from its source to its target. */
export interface DepthLink {
  fromId: string
  toId: string
  shaft: Spline
}

/**
 * Where a relationship's line is drawn (`linkDepths`): with the higher of its two cards in paint order (`with`), so it
 * passes over whatever that card passes over, or under every card (none) where no card covers it that its own would be
 * drawn over, as every line is at rest; and the cards it tucks under (`tucked`): drawn between its two cards, they
 * cover where it leaves the lower, so there it is drawn at that card's depth, under them.
 */
export interface LinkDepth {
  with: string | undefined
  tucked: readonly string[]
}

/** Points along a line, `linkDepthSamples` to each of its segments, from its start. */
function pointsAlong(shaft: Spline): Point[] {
  const points: Point[] = shaft.length ? [shaft[0]!] : []
  for (let index = 0; index + segmentPoints < shaft.length; index += segmentPoints) {
    const [p, c1, c2, q] = shaft.slice(index, index + cubicPoints) as [Point, Point, Point, Point]
    for (let step = 1; step <= linkDepthSamples; step++) {
      const t = step / linkDepthSamples,
        u = 1 - t
      const at = (key: 'x' | 'y') => u * u * u * p[key] + 3 * u * u * t * c1[key] + 3 * u * t * t * c2[key] + t * t * t * q[key]
      points.push({x: at('x'), y: at('y')})
    }
  }
  return points
}

const contains = (card: DepthCard, {x, y}: Point) => x > card.left && x < card.right && y > card.top && y < card.bottom

/**
 * Where each of `links` is drawn among `cards` (`LinkDepth`), `cards` in paint order. A line is drawn with the higher
 * of its cards, and from its lower card's end along its course, for as long as cards drawn between its two cover it,
 * it tucks under them: so nothing of a line shows over a card drawn over its own, and it passes over a card only where
 * the card it is drawn with does. A line no other card drawn under its higher one covers, past where it tucks, is drawn
 * under every card, as at rest, under the boundaries' headings. An end on something that isn't a card (a boundary, a
 * block's tray) is lower than every card.
 */
export function linkDepths(cards: readonly DepthCard[], links: readonly DepthLink[]): LinkDepth[] {
  const rank = new Map(cards.map((card, index) => [card.id, index]))
  return links.map(({fromId, toId, shaft}) => {
    const [from, to] = [rank.get(fromId) ?? -1, rank.get(toId) ?? -1]
    const [low, high] = from <= to ? [from, to] : [to, from]
    if (high < 0) return {with: undefined, tucked: []}
    const points = pointsAlong(shaft)
    if (from > to) points.reverse()
    // From the lower card's end, the cards between the two that cover the line until it first comes out from under them.
    const between = cards.slice(low + 1, high)
    const tucked = new Set<string>()
    let out = 0
    for (; out < points.length; out++) {
      const over = between.filter(card => contains(card, points[out]!))
      if (!over.length) break
      for (const card of over) tucked.add(card.id)
    }
    // Past that, whether a card its higher card is drawn over, not its own, covers it: only then must it rise with it.
    const under = cards.slice(0, high).filter(card => card.id !== fromId && card.id !== toId && !tucked.has(card.id))
    const covered = points.slice(out).some(point => under.some(card => contains(card, point)))
    if (!covered) return {with: undefined, tucked: []}
    return {with: cards[high]!.id, tucked: [...tucked]}
  })
}

/**
 * One thing the graph draws among its cards, in paint order (`stackedLayers`): a relationship's line, the marks drawn
 * over the lines under every card (`marks`: raised lines, junctions and boundary headings), a card, or the heads and
 * origins of the relationships ending on one (`ends`, keyed by `key`).
 */
export type StackedLayer<N, L> =
  | {kind: 'link'; link: L; tucked: readonly string[]}
  | {kind: 'marks'}
  | {kind: 'card'; node: N}
  | {kind: 'ends'; key: string; headed: readonly L[]; started: readonly L[]}

/**
 * The paint order of a graph's lines, cards and line ends, each card at one depth with its links (`depths`, see
 * `linkDepths`): first the lines between no cards and the marks over them, and the ends on what isn't a card; then each
 * card in `cards` order, after the lines drawn with it and before the heads and origins on it. So a card covers what
 * is drawn on every card under it, its own links' ends included, and nothing of a link shows over a card drawn over
 * its own. One keyed list, whether or not cards overlap: a card or line keeps its element as a move starts or ends.
 */
export function stackedLayers<N extends {id: string}, L extends {edge: {fromId: string; toId: string}}>(
  cards: readonly N[],
  links: readonly L[],
  depths: readonly LinkDepth[],
): StackedLayer<N, L>[] {
  const ids = new Set(cards.map(card => card.id))
  const drawnWith = new Map<string, {link: L; tucked: readonly string[]}[]>(),
    headed = new Map<string, L[]>(),
    started = new Map<string, L[]>()
  const bottom: {link: L; tucked: readonly string[]}[] = []
  const add = <T>(buckets: Map<string, T[]>, id: string, item: T) => {
    const bucket = buckets.get(id)
    if (bucket) bucket.push(item)
    else buckets.set(id, [item])
  }
  for (const [index, link] of links.entries()) {
    const depth = depths[index]
    const drawn = {link, tucked: depth?.tucked ?? []}
    if (depth?.with === undefined) bottom.push(drawn)
    else add(drawnWith, depth.with, drawn)
    add(headed, link.edge.toId, link)
    add(started, link.edge.fromId, link)
  }
  const layers: StackedLayer<N, L>[] = [
    ...bottom.map(({link, tucked}) => ({kind: 'link' as const, link, tucked})),
    {kind: 'marks'},
    {
      kind: 'ends',
      key: 'off cards',
      headed: links.filter(link => !ids.has(link.edge.toId)),
      started: links.filter(link => !ids.has(link.edge.fromId)),
    },
  ]
  for (const node of cards) {
    layers.push(
      ...(drawnWith.get(node.id) ?? []).map(({link, tucked}) => ({kind: 'link' as const, link, tucked})),
      {kind: 'card', node},
      {kind: 'ends', key: `card ${node.id}`, headed: headed.get(node.id) ?? [], started: started.get(node.id) ?? []},
    )
  }
  return layers
}
