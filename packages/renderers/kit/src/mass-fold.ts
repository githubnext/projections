// Mass changes: a dozen or more sibling items removed (or added) together, folded into one card that counts them
// ("48 tables removed") and opens in place, so a comparison that drops a whole schema stays one readable frame.
import type {Extraction} from '@githubnext/projections-schemas'
import type {ComparisonModel} from './model.js'
import {containmentOf, foldGroups, siblingGroups} from './mass-fold/groups.js'
import {foldedModel} from './mass-fold/folded.js'
import {foldRelationships} from './mass-fold/links.js'
import type {MassFolded, MassFoldOptions} from './mass-fold/model.js'

export {foldMassSteps} from './mass-fold/steps.js'
export {isMassFold, massFoldLabel, massFoldMinimum, massFoldPrefix} from './mass-fold/model.js'
export type {MassFold, MassFolded, MassFoldOptions, MassStatus} from './mass-fold/model.js'

/**
 * Folds every run of `minimum` or more sibling items removed together, or added together, into one card: items of
 * one kind with the same status in the same container (or at the top level, outside any, sharing their neighbours
 * unless not `byNeighbors`) when the container itself stays. The card takes their kind and status, so it is drawn in the removed (or added) style, and counts them with the
 * definition's noun (`48 tables removed`). It stands for the items, the parts they contain and the relationships among
 * them; a relationship from one of them to an item that stays is drawn once from the card, for each item, kind and
 * direction. Steps place the card and its links in the first step that changes what they stand for. A fold in `open`
 * draws its items, and its card stays, labeled `Hide 48 removed tables`, as the way to fold them again. A model with no
 * such run is returned as it is.
 */
export function foldMassChanges<X extends Extraction>(model: ComparisonModel<X>, options: MassFoldOptions = {}): MassFolded<X> {
  const none: MassFolded<X> = {model, folds: new Map(), folded: new Map(), stands: new Map()}
  if (model.mode !== 'comparison') return none
  const tree = containmentOf(model)
  // eslint-disable-next-line @typescript-eslint/no-deprecated -- The UK-spelled option stays until 0.17.0 (deprecations: renderer-uk-names).
  const byNeighbors = options.byNeighbors ?? options.byNeighbours
  const folding = foldGroups(model, tree, siblingGroups(model, tree, byNeighbors), options)
  if (!folding.folds.size) return none
  const kept = foldRelationships(model, folding)
  return foldedModel(model, folding, kept)
}
