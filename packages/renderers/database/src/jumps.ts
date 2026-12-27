// How a row or card that changes place is drawn between two stages: a row that changes order, and a card that changes
// namespace, fade out at one place and in at the other, rather than sliding through what lies between (`interpolate.ts`).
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

/** A row's height between its two stages' (`ha`, `hb`), or, on a card that changes namespace, its drawn stage's (`drawn`). */
export function rowHeight(ha: number | undefined, hb: number | undefined, drawn: number | undefined, mix: number): number {
  if (drawn !== undefined) return drawn
  if (ha !== undefined && hb !== undefined) return lerp(ha, hb, mix)
  return hb ?? ha ?? schemaMetrics.row
}

/** How much of a row its card has room for: all of a row both stages have, and none of one a jumping card's drawn stage lacks. */
export function rowRoom(both: boolean, card: {height: number; jumping: boolean}, top: number, height: number, drawn: boolean): number {
  if (card.jumping && !drawn) return 0
  if (both) return 1
  return Math.max(0, Math.min(1, (card.height - top) / height))
}

/**
 * A card's place (or header) between two stages: `moved` of the way, or, for a card that changes namespace (no `moved`),
 * at one stage's place or the other's, either side of the crossover, where it is faded out.
 */
export function cardBetween<T>(x: T, y: T, blend: (x: T, y: T, t: number) => T, moved: number | undefined, mix: number): T {
  if (moved === undefined) return showsAfter(mix) ? y : x
  return blend(x, y, moved)
}
