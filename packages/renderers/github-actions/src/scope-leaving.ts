// What only the layout a scope switch leaves draws: its cards and arrows, fading out where they were over the move's
// first half, from as present as they were drawn, so none vanishes as the move begins.
import {redrawPresence, type Point} from '@githubnext/projections-renderer-kit'
import {showsAfter} from '@githubnext/projections-renderer-sdk/crossover'

/** The rows and links a layout draws: its cards by ID, its arrows by key and the cards they join. */
export interface Drawing<Node extends {id: string}, Link extends {key: string; from: string; to: string}> {
  nodes: readonly Node[]
  links: readonly Link[]
}

/** How present something only the layout left draws is, `mix` of the way through the move: gone by its middle. */
export const leavingPresence = (mix: number, was: number): number => (showsAfter(mix) ? 0 : redrawPresence(mix) * was)

/**
 * What a move draws, `mix` of the way: `to`'s cards and arrows, and those only `from` drew while they fade
 * (`drawn`, `routed`: whether the move still draws a card or an arrow).
 */
export function drawingBetween<Node extends {id: string}, Link extends {key: string; from: string; to: string}>(
  from: Drawing<Node, Link> | undefined,
  to: Drawing<Node, Link>,
  drawn: (id: string) => boolean,
  routed: (key: string) => boolean,
): Drawing<Node, Link> {
  const [nodes, links] = [new Set(to.nodes.map(node => node.id)), new Set(to.links.map(link => link.key))]
  return {
    nodes: [...to.nodes, ...(from?.nodes ?? []).filter(node => !nodes.has(node.id) && drawn(node.id))],
    links: [...to.links, ...(from?.links ?? []).filter(link => !links.has(link.key) && routed(link.key))],
  }
}

/** A card's size, by its two sides. */
interface Sides {
  width: number
  height: number
}

/** `part`'s share of `whole`: 1 where either isn't known. */
const share = (whole: number | undefined, part: number | undefined) =>
  whole !== undefined && whole > 0 && part !== undefined ? part / whole : 1

/**
 * How far `point`, on a card centred at `centre` at `size`, is drawn from there when the card is drawn centred at
 * `drawn` at `sized`: at the same place on its face, so a route's end stays on the card as it moves, grows or shrinks.
 */
export function carriedOffset(point: Point, centre: Point, size: Sides | undefined, drawn: Point, sized: Sides | undefined): Point {
  const [across, down] = [share(size?.width, sized?.width), share(size?.height, sized?.height)]
  return {x: drawn.x + (point.x - centre.x) * across - point.x, y: drawn.y + (point.y - centre.y) * down - point.y}
}

/** A note one layout draws on a card and the other doesn't (the needs it leaves out): how many, and how present. */
export interface MovingNote {
  count: number
  presence: number
}

/**
 * Each card's note `mix` of the way from `from` to `to`: one both draw stays (rising to whole from as present as it
 * was), one only `to` draws grows in, and one only `from` drew shrinks away, so a card grows or shrinks with it.
 */
export function needsBetween(
  from: ReadonlyMap<string, MovingNote> | undefined,
  to: ReadonlyMap<string, MovingNote> | undefined,
  mix: number,
): Map<string, MovingNote> {
  const needs = new Map<string, MovingNote>()
  for (const [id, note] of to ?? []) {
    const was = from?.get(id)?.presence ?? 0
    needs.set(id, {count: note.count, presence: was + (1 - was) * mix})
  }
  for (const [id, note] of from ?? []) {
    const presence = note.presence * (1 - mix)
    if (!needs.has(id) && presence > 0) needs.set(id, {count: note.count, presence})
  }
  return needs
}
