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
  /** How many relationships between presented rows aren't drawn, an end of theirs left out. */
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
  const parents = new Map<string, string>()
  // Each relationship's ends between presented rows, per revision.
  const links: [string, string][][] = []
  for (const change of model.relationships) {
    const ends = new Set<string>()
    const pairs: [string, string][] = []
    for (const side of ['before', 'after'] as const) {
      const relationship = change[side]
      if (!relationship) continue
      const from = model.entityRow[side].get(relationship.from) ?? relationship.from
      const to = model.entityRow[side].get(relationship.to) ?? relationship.to
      if (from === to || !presented.has(from) || !presented.has(to)) continue
      const key = `${from}\n${to}`
      if (ends.has(key)) continue
      ends.add(key)
      pairs.push([from, to])
      for (const [one, other] of [
        [from, to],
        [to, from],
      ] as const) {
        const known = neighbours.get(one) ?? new Set<string>()
        known.add(other)
        neighbours.set(one, known)
      }
      if (relationship.kind === 'contains' && !parents.has(to)) parents.set(to, from)
    }
    if (pairs.length) links.push(pairs)
  }
  const degree = (id: string) => neighbours.get(id)?.size ?? 0
  const changed = new Set(rows.filter(row => row.status !== 'unchanged').map(row => row.id))
  const ranked = [...presented].toSorted(
    (a, b) => Number(changed.has(b)) - Number(changed.has(a)) || degree(b) - degree(a) || compareIds(a, b),
  )
  const include = new Set<string>()
  for (const id of ranked) {
    if (include.size >= limit) break
    // A row comes with the boundaries that hold it, when they all fit.
    const chain: string[] = []
    for (let at: string | undefined = id; at !== undefined && !include.has(at) && !chain.includes(at); at = parents.get(at)) chain.push(at)
    if (include.size + chain.length <= limit) for (const member of chain) include.add(member)
  }
  return {
    include,
    total: rows.length,
    leftOut: rows.length - include.size,
    changesLeftOut: [...changed].filter(id => !include.has(id)).length,
    relationshipsLeftOut: links.filter(pairs => !pairs.some(([from, to]) => include.has(from) && include.has(to))).length,
  }
}
