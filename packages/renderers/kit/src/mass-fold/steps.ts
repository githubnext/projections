// Folding's steps: each fold's card and links in the first step that changes what they stand for.
import type {ModelStep} from '../model.js'

/**
 * Steps (a model's, or a schedule) with a fold's cards and links in place of what they stand for: each in the first
 * step that changes any of it, and in no other. A step left with nothing keeps its place, so timing doesn't move.
 */
export function foldMassSteps<S extends ModelStep>(
  steps: readonly S[],
  folding: {folds: ReadonlyMap<string, unknown>; folded: ReadonlyMap<string, string>; stands: ReadonlyMap<string, readonly string[]>},
): S[] {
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
