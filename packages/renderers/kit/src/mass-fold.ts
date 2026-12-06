// Mass changes: a dozen or more sibling items removed (or added) together, folded into one card that counts them
// ("48 tables removed") and opens in place, so a comparison that drops a whole schema stays one readable frame.
import type {Extraction} from '@githubnext/projections-schemas'
import type {ComparisonModel, ModelStep} from './model.js'
import type {Side} from './scope-parts.js'
import {containmentOf, foldGroups, siblingGroups} from './mass-fold/groups.js'
import {foldRelationships} from './mass-fold/links.js'
import type {MassFolded, MassFoldOptions} from './mass-fold/model.js'

export {isMassFold, massFoldLabel, massFoldMinimum, massFoldPrefix} from './mass-fold/model.js'
export type {MassFold, MassFolded, MassFoldOptions, MassStatus} from './mass-fold/model.js'

/**
 * Folds every run of `minimum` or more sibling items removed together, or added together, into one card: items of
 * one kind with the same status in the same container (or at the top level, outside any, sharing their neighbours
 * unless not `byNeighbours`) when the container itself stays. The card takes their kind and status, so it is drawn in the removed (or added) style, and counts them with the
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
  const folding = foldGroups(model, tree, siblingGroups(model, tree, options.byNeighbours), options)
  if (!folding.folds.size) return none
  const kept = foldRelationships(model, folding)
  const entities = [...model.entities.filter(row => !folding.hidden.has(row.id)), ...folding.rows]
  const relationships = [...kept, ...folding.links]
  const extraction = (side: Side): X => {
    const items = <T extends {id: string}>(list: readonly Partial<Record<Side, T>>[]) => list.flatMap(row => (row[side] ? [row[side]] : []))
    return {...model[side], entities: items(entities), relationships: items(relationships)}
  }
  const entityRow = (side: Side) =>
    new Map([
      ...[...model.entityRow[side]].filter(([, row]) => !folding.hidden.has(row)),
      ...folding.rows.filter(row => row[side]).map(row => [row.id, row.id] as const),
    ])
  const folded = {folds: folding.folds, folded: folding.hidden, stands: folding.stands}
  return {
    model: {
      ...model,
      before: extraction('before'),
      after: extraction('after'),
      entities,
      relationships,
      entityRow: {before: entityRow('before'), after: entityRow('after')},
      steps: foldMassSteps(model.steps, folded),
      ...(model.reverseSteps ? {reverseSteps: foldMassSteps(model.reverseSteps, folded)} : {}),
    },
    ...folded,
  }
}

/**
 * Steps (a model's, or a schedule) with a fold's cards and links in place of what they stand for: each in the first
 * step that changes any of it, and in no other. A step left with nothing keeps its place, so timing doesn't move.
 */
export function foldMassSteps<S extends ModelStep>(steps: readonly S[], folding: Pick<MassFolded, 'folds' | 'folded' | 'stands'>): S[] {
  if (!folding.stands.size) return [...steps]
  const placed = new Set<string>()
  const standsFor = new Map<string, string[]>()
  for (const [id, rows] of folding.stands) for (const row of rows) standsFor.set(row, [...(standsFor.get(row) ?? []), id])
  const isEntity = (id: string) => folding.folds.has(id)
  return steps.map(step => {
    const added: string[] = []
    for (const id of [...step.entities, ...step.relationships]) {
      for (const fold of standsFor.get(id) ?? []) {
        if (placed.has(fold)) continue
        placed.add(fold)
        added.push(fold)
      }
    }
    const keep = (id: string) => !folding.folded.has(id)
    return {
      ...step,
      entities: [...step.entities.filter(keep), ...added.filter(isEntity)],
      relationships: [...step.relationships.filter(keep), ...added.filter(id => !isEntity(id))],
    }
  })
}
