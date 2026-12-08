// What a dependency injection composition draws (the renderer message `drawn`, the kit's `drawnSize`): a card for each
// registration it shows, its parts read with it.
import {drawnSize} from '@githubnext/projections-renderer-kit'
import type {DrawnSize} from '@githubnext/projections-renderer-sdk/protocol'
import type {DiDiffUnit} from './diff-model.js'
import type {DiUnitFrame} from './transition.js'

/** A transition frame's cards that show, each a change when its registration is. */
export const transitionDrawn = (units: readonly DiUnitFrame[]): DrawnSize => drawnSize(units.filter(unit => unit.opacity > 0))

/**
 * The diff's cards, each a change when it takes a hue (`toned`, the diff's `unitTone`): one that only gained or lost
 * dependencies too.
 */
export function diffDrawn(units: readonly DiDiffUnit[], toned: (unit: DiDiffUnit) => boolean): DrawnSize {
  const hued = new Set(units.filter(toned).map(unit => unit.id))
  return drawnSize(units, id => hued.has(id))
}
