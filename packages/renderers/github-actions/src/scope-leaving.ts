// What only the layout a scope switch leaves draws: its cards and arrows, fading out where they were over the move's
// first half, from as present as they were drawn, so none vanishes as the move begins.
import {redrawPresence} from '@githubnext/projections-renderer-kit'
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
