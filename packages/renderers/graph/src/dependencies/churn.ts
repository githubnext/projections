import type {Entity} from '@githubnext/projections-schemas'
import type {EntityChange} from '@githubnext/projections-renderer-sdk/presentation'
import {isChanged} from '@githubnext/projections-renderer-kit'
import type {DependencyGraph} from './graph.js'
import {bothRecordSources, sourceChange} from './sources.js'
import {integrityPresenceLine} from './integrity.js'

/**
 * Finds transitive churn: changed transitive packages that say nothing a direct dependency's card doesn't. That is a
 * package that only changes with a direct dependency that changes (arrives, leaves or moves to another version): in
 * each revision it's in, that revision's graph reaches it only through changed direct dependencies. It is also a
 * package that only moved to another version: a version bump, or one installed under another key (npm's `pkg@1.2` for a
 * second copy) while a package of its name is in the other revision. A package new to the dependency tree, or gone from
 * it, under an unchanged direct dependency isn't churn, and neither is a package whose source changed (`sourceChange`)
 * or whose integrity hash was gained or lost at the same version (`integrityPresenceLine`):
 * another host, kind of source or contents is what a review of a lockfile looks for, so it is always shown. `replaced`
 * holds the changed direct dependencies.
 */
export function churn({rows, roots, rootSet, direct, childrenIn}: DependencyGraph) {
  const changed = (id: string) => {
    const row = rows.get(id)
    return row !== undefined && isChanged(row)
  }
  const replaced = new Set([...direct].filter(id => !rootSet.has(id) && changed(id)))
  const reachedIn = (side: 'before' | 'after') => {
    const present = (id: string) => rows.get(id)?.[side] !== undefined
    // Breadth-first from the roots in this revision, never through a replaced package.
    const reached = new Set(roots.filter(present))
    const queue = [...reached]
    // The queue grows as it is read: an array's iterator reaches the items pushed during the loop.
    for (const id of queue) {
      for (const child of childrenIn(side, id)) {
        if (reached.has(child) || replaced.has(child)) continue
        reached.add(child)
        queue.push(child)
      }
    }
    return reached
  }
  const reached = {before: reachedIn('before'), after: reachedIn('after')}
  const names = (side: 'before' | 'after') => new Set([...rows.values()].flatMap(row => row[side]?.label ?? []))
  const named = {before: names('before'), after: names('after')}
  const moved = (row: EntityChange<Entity>) =>
    row.status === 'modified' ||
    (row.after !== undefined && !row.before && named.before.has(row.after.label)) ||
    (row.before !== undefined && !row.after && named.after.has(row.before.label))
  const folded = new Set<string>()
  for (const [id, row] of rows) {
    if (rootSet.has(id) || direct.has(id) || !isChanged(row) || sourceChange(row)) continue
    if (bothRecordSources(row) && integrityPresenceLine(row)) continue
    const only = (!row.before || !reached.before.has(id)) && (!row.after || !reached.after.has(id))
    if (only || moved(row)) folded.add(id)
  }
  return {folded, replaced}
}
