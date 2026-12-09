// What a dependency injection composition draws (the renderer message `drawn`, the kit's `drawnSize`): a card for each
// registration it shows, its parts read with it, and its links read at the cards they join (the kit's `changedEnds`).
import {changedEnds, drawnSize} from '@githubnext/projections-renderer-kit'
import type {DrawnSize} from '@githubnext/projections-renderer-sdk/protocol'
import type {DiDiffUnit} from './diff-model.js'
import type {DiLinkFrame, DiUnitFrame} from './transition.js'

/** What shows of a transition frame: anything not wholly faded out. */
const showing = <T extends {opacity: number}>(items: readonly T[]) => items.filter(item => item.opacity > 0)

/**
 * A transition frame's cards that show, each a change when its registration is, or when a changed link that shows
 * starts or ends at it: a dependency that is only rewired is read at the cards it joins.
 */
export function transitionDrawn(units: readonly DiUnitFrame[], links: readonly DiLinkFrame[]): DrawnSize {
  const ends = changedEnds(showing(links))
  return drawnSize(showing(units), id => ends.has(id))
}

/**
 * The diff's cards, each a change when it takes a hue (`toned`, the diff's `unitTone`): one that only gained or lost
 * dependencies too, or when a changed link starts or ends at it (one whose optional or collection injection changed).
 */
export function diffDrawn(units: readonly DiDiffUnit[], links: readonly DiLinkFrame[], toned: (unit: DiDiffUnit) => boolean): DrawnSize {
  const hued = new Set(units.filter(toned).map(unit => unit.id))
  const ends = changedEnds(links)
  return drawnSize(units, id => hued.has(id) || ends.has(id))
}
