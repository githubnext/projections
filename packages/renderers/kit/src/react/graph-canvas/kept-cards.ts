// Which card a new view keeps in place: the one a new scope keeps, and the one a relayout mid-move keeps.
import type {GraphFrame} from '../../graph-transition.js'
import type {GraphAnchor} from './props.js'

/**
 * The card a new scope keeps in place: the first of the cards in view (`inView`, best first, see `useCardsInView`) that
 * both the frame drawn last and the new one draw, or none when none is. Before the view has been read (a scope chosen
 * as soon as a layout is drawn), the first card both draw in reading order, changed ones first: where a view opens.
 */
export function keptCard(inView: readonly string[], previous: GraphFrame, target: GraphFrame): string | undefined {
  const now = new Set(target.nodes.filter(node => !node.group).map(node => node.id))
  const shared = previous.nodes.filter(node => !node.group && now.has(node.id))
  if (!inView.length) {
    const changed = (node: (typeof shared)[number]) => Number(node.status !== 'unchanged')
    return shared.toSorted((a, b) => changed(b) - changed(a) || a.y - b.y || a.x - b.x)[0]?.id
  }
  const was = new Set(shared.map(node => node.id))
  return inView.find(id => was.has(id))
}

/**
 * The card a relayout mid-move keeps in place (`change`), and the card the frame drawn now (`previous`) draws in its
 * place: itself once drawn, or, while a move an activation started (`anchor`) still draws the card activated rather
 * than the one standing in its place (a boundary opening into its module, say), the card activated. None without a
 * card kept, or when neither is drawn.
 */
export function keptThrough(
  previous: GraphFrame,
  change: {to: string} | undefined,
  anchor: GraphAnchor | undefined,
): {from: string; to: string} | undefined {
  const stays = change?.to
  if (stays === undefined) return undefined
  const drawn = new Set(previous.nodes.map(node => node.id))
  if (drawn.has(stays)) return {from: stays, to: stays}
  return anchor?.to === stays && drawn.has(anchor.from) ? {from: anchor.from, to: stays} : undefined
}
