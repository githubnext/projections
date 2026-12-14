import type {Entity} from '@githubnext/projections-schemas'
import type {EntityChange} from '@githubnext/projections-renderer-sdk/presentation'
import {isChanged, type ComparisonModel, type ModelStep} from '@githubnext/projections-renderer-kit'
import {membershipKinds} from './kinds.js'

/**
 * Data key of the names a package's dependents import it under, sorted, when one of them is an alias: its own name
 * where a dependent uses it, and each alias (`["web-vitals", "web-vitals-soft-navs"]`). Its card's subtitle says the
 * aliases (see `importNote`).
 */
export const importNamesKey = 'importedAs'

/** A package's own name: its `data.name`, else its label. */
function ownName(entity: Entity): string {
  const name = entity.data?.name
  return typeof name === 'string' && name.length > 0 ? name : entity.label
}

/** A model whose packages say the aliases they are imported as, and how steps take the packages whose names change. */
export interface ImportNames {
  model: ComparisonModel
  /**
   * Adds each unchanged package whose names change to the first of `steps` that changes a dependency on it, so its
   * subtitle changes with that dependency. It stays unchanged: the dependency is the change.
   */
  inSteps: <S extends ModelStep>(steps: readonly S[]) => S[]
}

/**
 * Packages a dependency installs under another name, as an npm alias (`"web-vitals-soft-navs":
 * "npm:web-vitals@6.2.1"`) or a pnpm or Bun workspace alias does, record the names their dependents import them under
 * (`importNamesKey`): the dependency's `data.alias`, or the package's own name for a dependency without one. Without
 * it, a package installed both as itself and under an alias draws two cards with the same name, which reads as one
 * package installed twice. Like the ranges a version-less package is declared with (`withDeclaredRanges`), the names
 * are its dependents', not its own, so a package whose dependents change how they import it isn't modified; it changes
 * in the step of the dependency that changes them (`ImportNames.inSteps`).
 *
 * The names come from `source`, the whole comparison, so a scope that leaves some dependents out shows the same names
 * as the whole graph; they are applied to `model`'s rows.
 */
export function withImportNames(model: ComparisonModel, source: ComparisonModel = model): ImportNames {
  const sourceEntities = {before: new Map<string, Entity>(), after: new Map<string, Entity>()}
  for (const row of source.entities) {
    if (row.before) sourceEntities.before.set(row.id, row.before)
    if (row.after) sourceEntities.after.set(row.id, row.after)
  }
  const names = {before: new Map<string, Set<string>>(), after: new Map<string, Set<string>>()}
  const aliased = new Set<string>()
  // The changed dependencies on each package that change the name it is imported under there, or move it from or to
  // the package: a range update that keeps both is not one.
  const changes = new Map<string, Set<string>>()
  for (const row of source.relationships) {
    const imports = {before: '', after: ''}
    for (const side of ['before', 'after'] as const) {
      const relationship = row[side]
      if (!relationship || membershipKinds.has(relationship.kind)) continue
      const to = source.entityRow[side].get(relationship.to)
      const target = to === undefined ? undefined : sourceEntities[side].get(to)
      if (to === undefined || target === undefined) continue
      const alias = relationship.data?.alias
      const name = typeof alias === 'string' && alias.length > 0 ? alias : ownName(target)
      names[side].set(to, (names[side].get(to) ?? new Set()).add(name))
      if (name !== ownName(target)) aliased.add(to)
      imports[side] = JSON.stringify([to, name])
    }
    if (!isChanged(row) || imports.before === imports.after) continue
    for (const side of ['before', 'after'] as const) {
      const to = row[side] && source.entityRow[side].get(row[side].to)
      if (to !== undefined) changes.set(to, (changes.get(to) ?? new Set()).add(row.id))
    }
  }
  if (aliased.size === 0) return {model, inSteps: steps => [...steps]}
  const withNames = (side: 'before' | 'after', id: string, entity: Entity): Entity => {
    const imported = names[side].get(id)
    if (imported === undefined || ![...imported].some(name => name !== ownName(entity))) return entity
    return {...entity, data: {...entity.data, [importNamesKey]: [...imported].toSorted()}}
  }
  const shown = (list: readonly unknown[] | undefined) => JSON.stringify(list ?? [])
  // Unchanged packages whose names differ between the revisions, and the dependency changes that may have changed them.
  const renamed = new Map<string, Set<string>>()
  const entities = model.entities.map((row): EntityChange<Entity> => {
    if (!aliased.has(row.id)) return row
    const before = row.before && withNames('before', row.id, row.before),
      after = row.after && withNames('after', row.id, row.after)
    const dependencies = changes.get(row.id)
    if (row.status === 'unchanged' && dependencies && shown(importNamesOf(before)) !== shown(importNamesOf(after))) {
      renamed.set(row.id, dependencies)
    }
    return {...row, ...(before ? {before} : {}), ...(after ? {after} : {})}
  })
  const inSteps = <S extends ModelStep>(steps: readonly S[]): S[] => {
    const joined = new Map<number, string[]>()
    for (const [id, dependencies] of renamed) {
      if (steps.some(step => step.entities.includes(id))) continue
      const first = steps.findIndex(step => step.relationships.some(relationship => dependencies.has(relationship)))
      if (first >= 0) joined.set(first, [...(joined.get(first) ?? []), id])
    }
    return steps.map((step, index) => {
      const ids = joined.get(index)
      return ids ? {...step, entities: [...step.entities, ...ids]} : step
    })
  }
  return {
    model: renamed.size
      ? {
          ...model,
          entities,
          steps: inSteps(model.steps),
          ...(model.reverseSteps ? {reverseSteps: inSteps(model.reverseSteps)} : {}),
        }
      : {...model, entities},
    inSteps,
  }
}

/** The names a package's dependents import it under, when one is an alias (`importNamesKey`). */
function importNamesOf(entity: Entity | undefined): readonly unknown[] | undefined {
  const names = entity?.data?.[importNamesKey]
  return Array.isArray(names) ? names : undefined
}

/** The words before a package's aliases, by whether a dependent also imports it under its own name. */
const importNoteLead = {aliasesOnly: 'imported as', alsoOwnName: 'also imported as'} as const

/**
 * What a package's card says, under its name, of the aliases its dependents import it under (`importNamesKey`):
 * `imported as web-vitals-soft-navs`, or `also imported as web-vitals-soft-navs` when a dependent imports it under its
 * own name too. None for a package imported only under its own name.
 */
export function importNote(entity: Entity): string | undefined {
  const names = importNamesOf(entity)
  if (names === undefined) return undefined
  const own = ownName(entity)
  const aliases = names.filter((name): name is string => typeof name === 'string' && name !== own)
  if (aliases.length === 0) return undefined
  const lead = names.includes(own) ? importNoteLead.alsoOwnName : importNoteLead.aliasesOnly
  return `${lead} ${aliases.join(', ')}`
}
