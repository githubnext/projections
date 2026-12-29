// How a row that changes place is drawn between two stages: a row that changes order fades out at one place and in at
// the other, rather than sliding through its neighbors (`interpolate.ts`). Rows inside a card aren't cards, so decision
// 0114's glide on top doesn't apply to them.
import {showsAfter} from '@githubnext/projections-renderer-sdk/crossover'
import {lerp, smooth} from './fading.js'
import {schemaMetrics} from './schema.js'
import {jumpFadeSpan} from './constants.js'

/**
 * How present a row is that changes order (a jumper) at this point of the change: it fades out over the first
 * `jumpFadeSpan`, moves at the crossover and fades back in over the last, rather than sliding through its neighbours.
 * Every other row is wholly present.
 */
export function jumperOpacity(jumper: boolean, mix: number): number {
  if (!jumper) return 1
  else if (showsAfter(mix)) return smooth((mix - (1 - jumpFadeSpan)) / jumpFadeSpan)
  else return 1 - smooth(mix / jumpFadeSpan)
}

/** A row's height between its two stages' (`ha`, `hb`). */
export function rowHeight(ha: number | undefined, hb: number | undefined, mix: number): number {
  if (ha !== undefined && hb !== undefined) return lerp(ha, hb, mix)
  return hb ?? ha ?? schemaMetrics.row
}

/** How much of a row its card has room for: all of a row both stages have, else what its card's height leaves it. */
export function rowRoom(both: boolean, card: {height: number}, top: number, height: number): number {
  if (both) return 1
  return Math.max(0, Math.min(1, (card.height - top) / height))
}
