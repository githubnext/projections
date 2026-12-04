import type {DependencyGraph} from './graph.js'

/**
 * Transitive churn: the packages that arrive or leave only with a direct dependency that arrives or leaves. An added
 * package is churn when the after revision's graph reaches it only through added direct dependencies, and a removed
 * one when the before revision's reaches it only through removed ones. `replaced` holds those direct dependencies.
 */
export function churn({rows, roots, rootSet, direct, childrenIn}: DependencyGraph) {
  const oneSided = (id: string) => {
    const row = rows.get(id)
    return row !== undefined && Boolean(row.before) !== Boolean(row.after)
  }
  const replaced = new Set([...direct].filter(id => !rootSet.has(id) && oneSided(id)))
  const folded = new Set<string>()
  for (const side of ['before', 'after'] as const) {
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
    for (const [id, row] of rows) {
      const only = side === 'before' ? row.before && !row.after : row.after && !row.before
      if (only && !reached.has(id) && !rootSet.has(id) && !direct.has(id)) folded.add(id)
    }
  }
  return {folded, replaced}
}
