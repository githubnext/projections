// Which rows a list too long to draw whole draws: its changes, with the rows that contain them, then the rest.
import type {EntityChange} from '@githubnext/projections-renderer-sdk/presentation'
import type {ComparisonModel} from './model.js'

type Row = EntityChange<{id: string; kind: string}>

/** What a list draws of the rows it presents, and what it leaves out (see `listCap`). */
export interface ListCap {
  /** The rows drawn. */
  include: ReadonlySet<string>
  /** The changes and the rows that contain them, which are drawn however many they are. */
  kept: ReadonlySet<string>
  /** How many presented rows are left out, none of them changes. */
  leftOut: number
}

/**
 * The rows a list draws when it presents more than `limit` (`rows`, in list order): every change, each with the rows
 * that contain it (`contains`, in either revision), however many they are, then the other rows in list order up to the
 * limit. So the limit leaves out only rows that didn't change, and never a change. `changes` names the changes (a
 * Changes scope's); by default every row whose status isn't `unchanged`. Up to `limit`, every row is drawn.
 */
export function listCap(
  model: Pick<ComparisonModel, 'relationships' | 'entityRow'>,
  rows: readonly Row[],
  limit: number,
  changes?: ReadonlySet<string>,
): ListCap {
  const presented = new Set(rows.map(row => row.id))
  const isChange = (row: Row) => (changes ? changes.has(row.id) : row.status !== 'unchanged')
  const parents = new Map<string, Set<string>>()
  for (const change of model.relationships) {
    for (const side of ['before', 'after'] as const) {
      const relationship = change[side]
      if (relationship?.kind !== 'contains') continue
      const from = model.entityRow[side].get(relationship.from),
        to = model.entityRow[side].get(relationship.to)
      if (from === undefined || to === undefined || from === to || !presented.has(from) || !presented.has(to)) continue
      parents.set(to, (parents.get(to) ?? new Set()).add(from))
    }
  }
  const kept = new Set<string>()
  // Every change, with every row that contains it, in either revision.
  const pending = rows.filter(isChange).map(row => row.id)
  for (let at = pending.pop(); at !== undefined; at = pending.pop()) {
    if (kept.has(at)) continue
    kept.add(at)
    pending.push(...(parents.get(at) ?? []))
  }
  if (rows.length <= limit) return {include: presented, kept, leftOut: 0}
  const include = new Set(kept)
  for (const row of rows) {
    if (include.size >= limit) break
    include.add(row.id)
  }
  return {include, kept, leftOut: rows.length - include.size}
}
