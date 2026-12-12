// Folding (see `foldMassChanges`, `foldIdenticalChanges`): the model with the folds' cards and links in place.
import type {Extraction} from '@githubnext/projections-schemas'
import type {ComparisonModel} from '../model.js'
import type {Side} from '../scope-parts.js'
import type {Folding} from './groups.js'
import {foldMassSteps} from './steps.js'

/**
 * A model with `folding`'s cards and links in place of what they stand for (`foldMassChanges`, `foldIdenticalChanges`):
 * its rows, both revisions, each revision's entity rows and its steps; `kept` are the relationships that stay.
 */
export function foldedModel<X extends Extraction, F extends {presents: string[]}>(
  model: ComparisonModel<X>,
  folding: Folding<X, F>,
  kept: ComparisonModel<X>['relationships'],
): {
  model: ComparisonModel<X>
  folds: ReadonlyMap<string, F>
  folded: ReadonlyMap<string, string>
  stands: ReadonlyMap<string, readonly string[]>
} {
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
