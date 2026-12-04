import {followContext, type ComparisonModel} from '@githubnext/projections-renderer-kit'

/**
 * What the Changes scope keeps beside a dependency graph's changes: the path that pulls each one in, from the
 * workspace. A changed package keeps everything that depends on it; a changed dependency keeps what depends on the
 * package that declares it. The package it points at is drawn as its end, without its other dependents, which have
 * nothing to do with the change.
 */
export function dependencyContext(all: ComparisonModel, changes: ReadonlySet<string>): Set<string> {
  const dependents = new Set(all.entities.filter(row => changes.has(row.id)).map(row => row.id))
  for (const row of all.relationships) {
    if (!changes.has(row.id)) continue
    for (const side of ['before', 'after'] as const) {
      const item = row[side]
      const from = item && all.entityRow[side].get(item.from)
      if (from !== undefined) dependents.add(from)
    }
  }
  return followContext(all, dependents, {incoming: () => true})
}
