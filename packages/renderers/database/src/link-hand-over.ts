// The last resort before a link is redrawn in a move between layouts: one route handed over to the other.
import {padSlots} from '@githubnext/projections-renderer-kit'
import type {LinkShape} from './links.js'
import {crossingsOf, type LinkMorph} from './link-morph.js'

const zeros = (count: number) => Array.from({length: count}, () => 0)

/**
 * The morph between two drawings of a link that `linkMorph` can't line up (each crosses ranks the other doesn't, at
 * both ends), as when a scope switch moves its cards to other ranks: `from`'s crossings shrink into its dependent's
 * end while `to`'s grow out of its principal's, so the link stays drawn, attached at both ends, throughout. Undefined
 * for another layout or side, or a lane or loop, which has one fixed shape.
 */
export function handOverMorph(from: LinkShape, to: LinkShape): LinkMorph | undefined {
  if (from.mode !== to.mode || from.sides[0] !== to.sides[0] || from.sides[1] !== to.sides[1]) return undefined
  if (from.mode !== 'columns' || from.sides[0] === from.sides[1]) return undefined
  const a = crossingsOf(from.route),
    b = crossingsOf(to.route)
  return {
    from,
    to,
    slots: [padSlots(a, 0, b.length), padSlots(b, a.length, 0)],
    tracks: [
      [...from.tracks, ...zeros(b.length)],
      [...zeros(a.length), ...to.tracks],
    ],
  }
}
