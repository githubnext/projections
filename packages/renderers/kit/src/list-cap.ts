// Which rows a list too long to draw whole draws: its changes, then the rows that contain them, then the rest.
import type {EntityChange} from '@githubnext/projections-renderer-sdk/presentation'
import type {ComparisonModel} from './model.js'

type Row = EntityChange<{id: string; kind: string}>

/** What a list draws of the rows it presents, and what it leaves out (see `listCap`). */
export interface ListCap {
  /** The rows drawn. */
  include: ReadonlySet<string>
  /** How many presented rows are left out. */
  leftOut: number
  /** How many of the rows left out are changes. */
  changesLeftOut: number
}

/**
 * The rows a list draws when it presents more than `limit` (`rows`, in list order): every change first, each with the
 * rows that contain it (`contains`, in either revision) when they fit, then the other rows in list order. When the
 * changes alone are more, each kind of change (its status and its entity's kind) takes its turn, a row at a time in
 * list order, so a few added declarations are never crowded out by many modified ones. `changes` names the changes
 * (a Changes scope's); by default every row whose status isn't `unchanged`. Up to `limit`, every row is drawn.
 */
export function listCap(
  model: Pick<ComparisonModel, 'relationships' | 'entityRow'>,
  rows: readonly Row[],
  limit: number,
  changes?: ReadonlySet<string>,
): ListCap {
  const presented = new Set(rows.map(row => row.id))
  if (rows.length <= limit) return {include: presented, leftOut: 0, changesLeftOut: 0}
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
  // Each kind of change in list order, the kinds in the order they first appear, taking turns.
  const kinds = new Map<string, Row[]>()
  for (const row of rows) {
    if (!isChange(row)) continue
    const key = `${row.status} ${(row.after ?? row.before)?.kind ?? ''}`
    kinds.set(key, [...(kinds.get(key) ?? []), row])
  }
  const turns: Row[] = []
  const queues = [...kinds.values()]
  const longest = Math.max(0, ...queues.map(queue => queue.length))
  for (let turn = 0; turn < longest; turn++) {
    for (const queue of queues) {
      const row = queue[turn]
      if (row) turns.push(row)
    }
  }
  const include = new Set<string>()
  for (const row of turns) {
    if (include.size >= limit) break
    // A change comes with every row that contains it, in either revision, when they all fit.
    const chain = new Set<string>()
    const pending = [row.id]
    for (let at = pending.pop(); at !== undefined; at = pending.pop()) {
      if (include.has(at) || chain.has(at)) continue
      chain.add(at)
      pending.push(...(parents.get(at) ?? []))
    }
    if (include.size + chain.size <= limit) for (const id of chain) include.add(id)
    else if (include.size < limit) include.add(row.id)
  }
  for (const row of rows) {
    if (include.size >= limit) break
    include.add(row.id)
  }
  return {
    include,
    leftOut: rows.length - include.size,
    changesLeftOut: rows.filter(row => isChange(row) && !include.has(row.id)).length,
  }
}
