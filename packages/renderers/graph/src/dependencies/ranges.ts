import type {Entity} from '@githubnext/projections-schemas'
import type {EntityChange} from '@githubnext/projections-renderer-sdk/presentation'
import type {ComparisonModel, ModelStep} from '@githubnext/projections-renderer-kit'
import {isRootEntity, membershipKinds, sideOf} from './kinds.js'
import {declaredRangeKey, versionOf} from './versions.js'

/** A model whose version-less packages show their declared ranges, and how a step takes the packages that changed. */
export interface DeclaredRanges {
  model: ComparisonModel
  /** Adds to a step each package whose declared range changes in it, with the declaration that changes it. */
  inStep: <S extends ModelStep>(step: S) => S
}

/**
 * Packages without a resolved version in either revision (no lockfile, or one that doesn't record them) show the
 * ranges their dependents declare (`^1.2`, or `^1.2, ~1.4` when they differ), where a resolved package shows its
 * version. Without it, a declared range update (`^1.2` → `^1.3`) changes only the declaration, and the package's
 * card would look unchanged; with it, the package is modified, its card shows `^1.2 → ^1.3`, and it is counted and
 * stepped with its declaration.
 */
export function withDeclaredRanges(model: ComparisonModel): DeclaredRanges {
  const ranges = {before: new Map<string, Set<string>>(), after: new Map<string, Set<string>>()}
  // Each package's declarations whose range changes.
  const updates = new Map<string, Set<string>>()
  for (const row of model.relationships) {
    if (membershipKinds.has(sideOf(row).kind)) continue
    const targets = new Set<string>()
    for (const side of ['before', 'after'] as const) {
      const relationship = row[side]
      const range = relationship?.data?.version
      const to = relationship && model.entityRow[side].get(relationship.to)
      if (to === undefined || typeof range !== 'string' || !range) continue
      ranges[side].set(to, (ranges[side].get(to) ?? new Set()).add(range))
      targets.add(to)
    }
    if (row.status === 'modified' && row.before?.data?.version !== row.after?.data?.version) {
      for (const to of targets) updates.set(to, (updates.get(to) ?? new Set()).add(row.id))
    }
  }
  const declared = (side: 'before' | 'after', id: string) => {
    const set = ranges[side].get(id)
    return set === undefined || set.size === 0 ? undefined : [...set].toSorted().join(', ')
  }
  const withRange = (entity: Entity, range: string | undefined): Entity =>
    range === undefined ? entity : {...entity, data: {...entity.data, [declaredRangeKey]: range}}
  const changed = new Map<string, Set<string>>()
  const entities = model.entities.map((row): EntityChange<Entity> => {
    const sides = [row.before, row.after].filter((entity): entity is Entity => entity !== undefined)
    if (sides.some(entity => isRootEntity(entity) || versionOf(entity) !== undefined)) return row
    const before = declared('before', row.id),
      after = declared('after', row.id)
    if (before === undefined && after === undefined) return row
    const declarations = updates.get(row.id)
    const updated = row.status === 'unchanged' && before !== after && declarations !== undefined
    if (updated) changed.set(row.id, declarations)
    return {
      ...row,
      ...(row.before ? {before: withRange(row.before, before)} : {}),
      ...(row.after ? {after: withRange(row.after, after)} : {}),
      ...(updated ? {status: 'modified' as const} : {}),
    }
  })
  const inStep = <S extends ModelStep>(step: S): S => {
    const joined = [...changed].filter(
      ([id, declarations]) => !step.entities.includes(id) && step.relationships.some(relationship => declarations.has(relationship)),
    )
    return joined.length ? {...step, entities: [...step.entities, ...joined.map(([id]) => id)]} : step
  }
  return {
    model: changed.size
      ? {
          ...model,
          entities,
          steps: model.steps.map(inStep),
          ...(model.reverseSteps ? {reverseSteps: model.reverseSteps.map(inStep)} : {}),
        }
      : {...model, entities},
    inStep,
  }
}
