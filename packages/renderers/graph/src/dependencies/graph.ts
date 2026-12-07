import type {Relationship} from '@githubnext/projections-schemas'
import type {EntityChange} from '@githubnext/projections-renderer-sdk/presentation'
import {compareIds, type ComparisonModel} from '@githubnext/projections-renderer-kit'
import {isIndirect, isRootEntity, membershipKinds, sideOf} from './kinds.js'

/**
 * The dependency graph of both revisions at once, by row: its dependency edges, roots and direct dependencies, and
 * each row's breadth-first depth from the roots and the row that first pulls it in.
 */
export function dependencyGraph(model: ComparisonModel) {
  const rows = new Map(model.entities.map(row => [row.id, row]))
  const ids = [...rows.keys()].toSorted(compareIds)
  const edges = model.relationships.filter(row => !membershipKinds.has(sideOf(row).kind))
  // A relationship's ends, as rows, in one revision: none when it isn't in that revision.
  const sideEndpoints = (row: EntityChange<Relationship>, side: 'before' | 'after') => {
    const version = row[side]
    const from = version && model.entityRow[side].get(version.from),
      to = version && model.entityRow[side].get(version.to)
    return from !== undefined && to !== undefined ? [{from, to}] : []
  }
  const endpoints = (row: EntityChange<Relationship>) => [...sideEndpoints(row, 'before'), ...sideEndpoints(row, 'after')]
  const out = new Map<string, Set<string>>(ids.map(id => [id, new Set()]))
  const incoming = new Set<string>()
  // Each row's children that some revision declares, not only needs (see `isIndirect`).
  const declared = new Map<string, Set<string>>()
  for (const row of edges) {
    for (const {from, to} of endpoints(row)) {
      out.get(from)?.add(to)
      incoming.add(to)
    }
    for (const side of ['before', 'after'] as const) {
      if (!row[side] || isIndirect(row[side])) continue
      for (const {from, to} of sideEndpoints(row, side)) declared.set(from, (declared.get(from) ?? new Set()).add(to))
    }
  }
  const children = (id: string) => [...(out.get(id) ?? [])].toSorted(compareIds)
  // Per-revision outgoing edges, used when reachability depends on a single revision's graph.
  const sides = {before: new Map<string, Set<string>>(), after: new Map<string, Set<string>>()}
  for (const row of edges) {
    for (const side of ['before', 'after'] as const) {
      for (const {from, to} of sideEndpoints(row, side)) sides[side].set(from, (sides[side].get(from) ?? new Set()).add(to))
    }
  }
  const childrenIn = (side: 'before' | 'after', id: string) => [...(sides[side].get(id) ?? [])].toSorted(compareIds)

  let roots = ids.filter(id => {
    const row = rows.get(id)!
    return [row.before, row.after].some(entity => entity && isRootEntity(entity))
  })
  // A graph without declared roots starts from what nothing depends on.
  if (!roots.length) roots = ids.filter(id => !incoming.has(id))
  const rootSet = new Set(roots)
  const direct = new Set(roots.flatMap(id => children(id).filter(child => declared.get(id)?.has(child))).filter(id => !rootSet.has(id)))

  // Breadth-first from the roots, in ID order: each row's depth and the row that first pulls it in.
  const depth = new Map<string, number>(roots.map(id => [id, 0]))
  const parent = new Map<string, string>()
  for (let queue = [...roots], index = 0; index < queue.length; index += 1) {
    const id = queue[index]!
    for (const child of children(id)) {
      if (!depth.has(child)) {
        depth.set(child, depth.get(id)! + 1)
        parent.set(child, id)
        queue.push(child)
      }
    }
  }
  return {rows, ids, edges, endpoints, sideEndpoints, children, childrenIn, roots, rootSet, direct, depth, parent}
}

export type DependencyGraph = ReturnType<typeof dependencyGraph>
