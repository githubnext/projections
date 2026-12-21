// How present each card, module frame and arrow is drawn as a scope switch moves the picture.
import {arrivalPresence, redrawPresence} from '@githubnext/projections-renderer-kit'
import {showsAfter} from '@githubnext/projections-renderer-sdk/crossover'

/**
 * How a move `mix` (0 to 1) of the way along sets each item's presence in `arriving`, each fade starting from how
 * present the item was drawn as the move began (`last`, a move turned back mid-way): one only the new layout draws
 * comes in (`comes`); one both draw comes back to whole from there (`stays`); one only the old layout draws fades out
 * from there where it was, mirroring what arrives (`leaves`); and an arrow drawn again on another course fades out on
 * its old one from there, then in on its new one (`redrawn`).
 */
export function scopePresence(last: ReadonlyMap<string, number>, arriving: Map<string, number>, mix: number) {
  const comes = arrivalPresence(mix, false)
  const goes = arrivalPresence(1 - mix, false)
  const presentWas = (key: string) => last.get(key) ?? 1
  return {
    comes,
    stays: (key: string) => {
      const present = last.get(key)
      if (present !== undefined) arriving.set(key, present + (1 - present) * comes)
    },
    leaves: (key: string) => arriving.set(key, presentWas(key) * goes),
    redrawn: (key: string) => arriving.set(key, showsAfter(mix) ? redrawPresence(mix) : redrawPresence(mix) * presentWas(key)),
  }
}
