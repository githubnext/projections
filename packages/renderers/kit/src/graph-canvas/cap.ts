// Which entities a graph too large to lay out whole draws: its changes, then its most connected entities.
import type {ComparisonModel} from '../model.js'
import {compareIds} from '../layout.js'

/** What a graph canvas lays out of the rows it presents, and what it leaves out (see `graphCap`). */
export interface GraphCap {
  /** The rows laid out. */
  include: ReadonlySet<string>
  /** How many rows the view presents (every row, or those `visibleIds` names). */
  total: number
  /** How many presented rows are left out. */
  leftOut: number
  /** How many of the rows left out are changes. */
  changesLeftOut: number
  /** How many relationships the presented rows would draw that aren't drawn, an end of theirs left out. */
  relationshipsLeftOut: number
}

/**
 * The rows a graph lays out when it presents more than `limit`: every change first (the most connected of them when
 * they alone are more), then the most connected unchanged rows (the hubs: most distinct neighbours, then ID), each with
 * the boundaries that contain it, so the structure a reader most needs stays and the relationships among what is kept
 * are drawn. Up to `limit`, every presented row is laid out.
 */
export function graphCap(model: ComparisonModel, limit: number, visibleIds?: ReadonlySet<string>): GraphCap {
  const rows = model.entities.filter(row => !visibleIds || visibleIds.has(row.id))
  const presented = new Set(rows.map(row => row.id))
  if (rows.length <= limit) return {include: presented, total: rows.length, leftOut: 0, changesLeftOut: 0, relationshipsLeftOut: 0}
  const neighbours = new Map<string, Set<string>>()
  const parents = new Map<string, Set<string>>()
  const add = (map: Map<string, Set<string>>, key: string, value: string) => map.set(key, (map.get(key) ?? new Set()).add(value))
  // Each relationship the whole view would draw, by its ends in every revision that has it: a transition draws one only
  // when all of them are laid out (see `transitionTiming`).
  const links: [string, string][][] = []
  for (const change of model.relationships) {
    const ends = (['before', 'after'] as const).flatMap(side => {
      const relationship = change[side]
      if (!relationship) return []
      const row = (id: string) => model.entityRow[side].get(id) ?? id
      return [{ends: [row(relationship.from), row(relationship.to)] as [string, string], contains: relationship.kind === 'contains'}]
    })
    if (!ends.every(({ends: [from, to]}) => presented.has(from) && presented.has(to))) continue
    links.push(ends.map(side => side.ends))
    for (const side of ends) {
      const [from, to] = side.ends
      if (from === to) continue
      add(neighbours, from, to)
      add(neighbours, to, from)
      // Either revision's boundary, so the cap is the same whichever way the comparison runs.
      if (side.contains) add(parents, to, from)
    }
  }
  const degree = (id: string) => neighbours.get(id)?.size ?? 0
  const changed = new Set(rows.filter(row => row.status !== 'unchanged').map(row => row.id))
  const ranked = [...presented].toSorted(
    (a, b) => Number(changed.has(b)) - Number(changed.has(a)) || degree(b) - degree(a) || compareIds(a, b),
  )
  const include = new Set<string>()
  for (const id of ranked) {
    if (include.size >= limit) break
    // A row comes with every boundary that holds it, in either revision, when they all fit.
    const chain = new Set<string>()
    const pending = [id]
    for (let at = pending.pop(); at !== undefined; at = pending.pop()) {
      if (include.has(at) || chain.has(at)) continue
      chain.add(at)
      pending.push(...(parents.get(at) ?? []))
    }
    if (include.size + chain.size <= limit) for (const member of chain) include.add(member)
  }
  return {
    include,
    total: rows.length,
    leftOut: rows.length - include.size,
    changesLeftOut: [...changed].filter(id => !include.has(id)).length,
    relationshipsLeftOut: links.filter(sides => !sides.every(([from, to]) => include.has(from) && include.has(to))).length,
  }
}
