import type {Entity, Relationship} from '@githubnext/projections-schemas'
import type {EntityChange} from '@githubnext/projections-renderer-sdk/presentation'
import {isChanged, type ComparisonModel, type ModelStep} from '@githubnext/projections-renderer-kit'
import {isRootEntity, membershipKinds, sideOf} from './kinds.js'
import {declaredRangeKey, versionOf} from './versions.js'

/** A model whose version-less packages show their declared ranges, and how steps take the packages that changed. */
export interface DeclaredRanges {
  model: ComparisonModel
  /**
   * Adds each package whose declared ranges change to the first of `steps` (forward steps, from Before) after which the
   * ranges its dependents declare differ from Before's. A card changes in one step, so it takes all of its After ranges
   * there.
   */
  inSteps: <S extends ModelStep>(steps: readonly S[]) => S[]
}

/** One declaration of a package with a range, by the row of the package it declares. */
interface Declaration {
  to: string
  range: string
}

type Side = 'before' | 'after'

/** A changed declaration on each side, when the package it declares or the range it names changes. */
type DeclarationChange = Partial<Record<Side, Declaration>>

/** How many declarations of each package name each range, by the package's row. */
type RangeCounts = Map<string, Map<string, number>>

/**
 * Packages without a resolved version in either revision (no lockfile, or one that doesn't record them) show the
 * ranges their dependents declare (`^1.2`, or `^1.2, ~1.4` when they differ), where a resolved package shows its
 * version. Without it, a declared range update (`^1.2` → `^1.3`) changes only the declaration, and the package's
 * card would look unchanged; with it, the package is modified, its card shows `^1.2 → ^1.3`, and it is counted and
 * stepped with its declaration. A package is modified when the set of ranges it is declared with changes: a range
 * appears that no dependent declared before, or one no dependent declares any more. A declaration added, removed,
 * moved (to another group or dependency type, so its relationship's ID changes) or updated to a range another
 * dependent already declares leaves the package as it is, since its card would show the same ranges on both sides;
 * the change shows on the edge. A declaration that keeps its range but declares another package takes the range from
 * one and gives it to the other.
 *
 * A modified package changes in the step after which its declarations name a different set of ranges than they
 * started with: when two dependents drop the same range in separate steps, it changes with the second, the last
 * declaration of that range.
 *
 * The ranges come from `source`, the whole comparison, so a scope that leaves some dependents out (the Changes scope)
 * shows the same ranges as the whole graph; they are applied to `model`'s rows.
 */
export function withDeclaredRanges(model: ComparisonModel, source: ComparisonModel = model): DeclaredRanges {
  const counts: Record<Side, RangeCounts> = {before: new Map(), after: new Map()}
  // Each changed declaration whose package or range changes, by its relationship's ID.
  const declarationChanges = new Map<string, DeclarationChange>()
  for (const row of source.relationships) {
    if (membershipKinds.has(sideOf(row).kind)) continue
    const change: DeclarationChange = {}
    for (const side of ['before', 'after'] as const) {
      const relationship = row[side],
        range = rangeOf(relationship)
      const to = relationship && source.entityRow[side].get(relationship.to)
      if (to === undefined || range === undefined) continue
      count(counts[side], to, range, 1)
      change[side] = {to, range}
    }
    if (isChanged(row) && !sameDeclaration(change.before, change.after)) declarationChanges.set(row.id, change)
  }
  const shown = (side: Side, id: string) => {
    const declared = rangesOf(counts[side].get(id))
    return declared.length === 0 ? undefined : declared.join(', ')
  }
  const withRange = (entity: Entity, range: string | undefined): Entity =>
    range === undefined ? entity : {...entity, data: {...entity.data, [declaredRangeKey]: range}}
  const changed = new Set<string>()
  const entities = model.entities.map((row): EntityChange<Entity> => {
    const sides = [row.before, row.after].filter((entity): entity is Entity => entity !== undefined)
    if (sides.some(entity => isRootEntity(entity) || versionOf(entity) !== undefined)) return row
    const before = shown('before', row.id),
      after = shown('after', row.id)
    if (before === undefined && after === undefined) return row
    const updated = row.status === 'unchanged' && before !== after
    if (updated) changed.add(row.id)
    return {
      ...row,
      ...(row.before ? {before: withRange(row.before, before)} : {}),
      ...(row.after ? {after: withRange(row.after, after)} : {}),
      ...(updated ? {status: 'modified' as const} : {}),
    }
  })
  const placed = <S extends ModelStep>(steps: readonly S[], from: Side): S[] => {
    const to: Side = from === 'before' ? 'after' : 'before'
    // The packages to step, with the ranges they start with and, as the steps apply, the declarations they have.
    const start = new Map<string, string>()
    for (const id of changed) {
      if (!steps.some(step => step.entities.includes(id))) start.set(id, rangesOf(counts[from].get(id)).join(', '))
    }
    const current: RangeCounts = new Map([...start.keys()].map(id => [id, new Map(counts[from].get(id))]))
    // Each package's first step that changes one of its declarations, which takes it when its ranges never differ
    // within `steps` (a scope's steps that leave some of its changed declarations out).
    const first = new Map<string, number>()
    steps.forEach((step, index) => {
      const touched = new Set<string>()
      for (const relationship of step.relationships) {
        const change = declarationChanges.get(relationship)
        if (change === undefined) continue
        for (const [declaration, delta] of [
          [change[from], -1],
          [change[to], 1],
        ] as const) {
          if (declaration === undefined || !current.has(declaration.to)) continue
          count(current, declaration.to, declaration.range, delta)
          touched.add(declaration.to)
          if (!first.has(declaration.to)) first.set(declaration.to, index)
        }
      }
      for (const id of touched) {
        if (rangesOf(current.get(id)).join(', ') === start.get(id)) continue
        first.set(id, index)
        current.delete(id)
      }
    })
    const joined = new Map<number, string[]>()
    for (const id of start.keys()) {
      const index = first.get(id)
      if (index !== undefined) joined.set(index, [...(joined.get(index) ?? []), id])
    }
    return steps.map((step, index) => {
      const ids = joined.get(index)
      return ids ? {...step, entities: [...step.entities, ...ids]} : step
    })
  }
  const inSteps = <S extends ModelStep>(steps: readonly S[]): S[] => placed(steps, 'before')
  return {
    model: changed.size
      ? {
          ...model,
          entities,
          steps: inSteps(model.steps),
          ...(model.reverseSteps ? {reverseSteps: placed(model.reverseSteps, 'after')} : {}),
        }
      : {...model, entities},
    inSteps,
  }
}

/** Adds `delta` declarations of `to` with `range`, dropping a range none declares any more. */
function count(counts: RangeCounts, to: string, range: string, delta: number): void {
  const ranges = counts.get(to) ?? new Map<string, number>()
  const total = (ranges.get(range) ?? 0) + delta
  if (total > 0) ranges.set(range, total)
  else ranges.delete(range)
  counts.set(to, ranges)
}

/** The ranges a package is declared with, sorted. */
function rangesOf(ranges: ReadonlyMap<string, number> | undefined): string[] {
  return [...(ranges?.keys() ?? [])].toSorted()
}

/** Whether two sides of a declaration name the same range for the same package. */
function sameDeclaration(before: Declaration | undefined, after: Declaration | undefined): boolean {
  return before?.to === after?.to && before?.range === after?.range
}

/** The range a declaration names: its `data.version` (`^1.2.0`). */
function rangeOf(relationship: Relationship | undefined): string | undefined {
  const range = relationship?.data?.version
  return typeof range === 'string' && range.length > 0 ? range : undefined
}
