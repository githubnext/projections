// What each entry point reaches: the rows and columns of the architecture's reach view. A request flow says where each
// entry point's flows leave the module as `reaches` relationships to `boundary` entities (an outside system, called or
// written: `data.system`, `data.write`); a module without them still lists, in `metadata.reaches`, the systems each route
// reaches. Each revision is read from whichever it has, and both meet at the system's name.
import type {Entity} from '@githubnext/projections-schemas'
import type {EntityChange} from '@githubnext/projections-renderer-sdk/presentation'
import {compareIds, type ChangeClassification, type ComparisonModel} from '@githubnext/projections-renderer-kit'

import {reachedOn, type Reach, type Side} from './reach-sources.js'

export {boundaryKind, reachKind, type Side} from './reach-sources.js'

/** One column: an outside system, by the name its boundaries give it (`data.system`) or `metadata.reaches` lists. */
export interface ReachColumn {
  key: string
  label: string
  change: ChangeClassification
}

/**
 * One cell: whether the entry point gained, lost or kept its reach of the system (modified when it newly writes to it, or
 * no longer does), and in each revision whether it writes to it (unknown for `metadata.reaches`, which doesn't say) and
 * the relationship that says it reaches it (none for `metadata.reaches`).
 */
export interface ReachCell {
  change: ChangeClassification
  writes: Partial<Record<Side, boolean>>
  ids: Partial<Record<Side, string>>
}

/** One row: an entry point, its label in each revision it is in, and its change in each system it reaches in either. */
export interface ReachRow {
  id: string
  label: string
  labels: Partial<Record<Side, string>>
  kind: string
  change: ChangeClassification
  cells: ReadonlyMap<string, ReachCell>
  /** Whether anything in the row changed: the entry point itself, or a system it reaches. */
  changed: boolean
}

export interface ReachTable {
  columns: readonly ReachColumn[]
  /** The rows by entry point kind, the kinds and rows in ID order. */
  groups: readonly (readonly [string, readonly ReachRow[]])[]
}

/** A row's change as a heading draws it: added, removed, renamed, or unchanged (a modified item stays in place). */
function headingChange(row: EntityChange<Entity>): ChangeClassification {
  if (row.status === 'added' || row.status === 'removed') return row.status
  return row.before && row.after && row.before.label !== row.after.label ? 'renamed' : 'unchanged'
}

/** Whether what one revision or both have arrived, left or stayed. */
function presence(before: boolean, after: boolean): ChangeClassification {
  if (before && after) return 'unchanged'
  return after ? 'added' : 'removed'
}

/** A cell's change: its presence in each revision, then, present in both, whether it newly writes or no longer does. */
function cellChange(before: Reach | undefined, after: Reach | undefined): ChangeClassification {
  if (!before) return 'added'
  if (!after) return 'removed'
  return before.write !== undefined && after.write !== undefined && before.write !== after.write ? 'modified' : 'unchanged'
}

/**
 * The reach table, or undefined when neither revision says anything of reach. One revision is its own baseline; in a
 * comparison, a revision that says nothing of reach reached nothing. A `reaches` relationship's `via` and `path` are
 * its explanation, so a change to them alone isn't one.
 */
export function reachTable(model: ComparisonModel): ReachTable | undefined {
  const after = reachedOn(model, 'after')
  const before = model.mode === 'comparison' ? reachedOn(model, 'before') : after
  if (!after && !before) return undefined
  const entities = new Map(model.entities.map(row => [row.id, row]))
  const rows: ReachRow[] = []
  const systems = new Map<string, {before: boolean; after: boolean}>()
  for (const id of new Set([...(before?.keys() ?? []), ...(after?.keys() ?? [])])) {
    const entry = entities.get(id)
    const entity = entry?.after ?? entry?.before
    if (!entry || !entity) continue
    const was = before?.get(id) ?? new Map<string, Reach>()
    const now = after?.get(id) ?? new Map<string, Reach>()
    const cells = new Map<string, ReachCell>()
    for (const system of new Set([...was.keys(), ...now.keys()])) {
      const [then, current] = [was.get(system), now.get(system)]
      const seen = systems.get(system) ?? {before: false, after: false}
      systems.set(system, {before: seen.before || then !== undefined, after: seen.after || current !== undefined})
      const writes = {
        ...(then?.write === undefined ? {} : {before: then.write}),
        ...(current?.write === undefined ? {} : {after: current.write}),
      }
      const ids = {...(then?.id === undefined ? {} : {before: then.id}), ...(current?.id === undefined ? {} : {after: current.id})}
      cells.set(system, {change: cellChange(then, current), writes, ids})
    }
    const change = headingChange(entry)
    const labels = {...(entry.before ? {before: entry.before.label} : {}), ...(entry.after ? {after: entry.after.label} : {})}
    const changed = change !== 'unchanged' || [...cells.values()].some(cell => cell.change !== 'unchanged')
    // The diff names a renamed entry point by both its labels.
    const label = change === 'renamed' ? `${labels.after} (was ${labels.before})` : entity.label
    rows.push({id, label, labels, kind: entity.kind, change, cells, changed})
  }
  if (!rows.length) return undefined
  const columns = [...systems].map(([system, seen]) => ({key: system, label: system, change: presence(seen.before, seen.after)}))
  return table(columns, rows)
}

/**
 * The table as one revision of a comparison draws it (`side`, the SDK's `comparisonSide`): Before without what arrives,
 * After without what leaves, each with its own labels and marks. The diff draws both, a renamed entry point by its new
 * label.
 */
export function reachOnSide(reach: ReachTable, side: 'diff' | 'before' | 'after'): ReachTable {
  if (side === 'diff') return reach
  const absent: ChangeClassification = side === 'before' ? 'added' : 'removed'
  const groups = reach.groups.flatMap(([kind, rows]) => {
    const kept = rows
      .filter(row => row.change !== absent)
      .map(row => ({
        ...row,
        label: row.labels[side] ?? row.label,
        cells: new Map([...row.cells].filter(([, cell]) => cell.change !== absent)),
      }))
    return kept.length ? [[kind, kept] as const] : []
  })
  return {columns: reach.columns.filter(column => column.change !== absent), groups}
}

/**
 * Columns with changes first, then those the most entry points reach, so a wide grid leads with what most of its rows
 * reach, then by label; rows grouped by kind, by label within.
 */
function table(columns: ReachColumn[], rows: ReachRow[]): ReachTable {
  const changedColumns = new Set(
    rows.flatMap(entry => [...entry.cells].filter(([, cell]) => cell.change !== 'unchanged').map(([key]) => key)),
  )
  const reached = new Map<string, number>()
  for (const entry of rows) for (const key of entry.cells.keys()) reached.set(key, (reached.get(key) ?? 0) + 1)
  const ordered = columns.toSorted(
    (a, b) =>
      Number(changedColumns.has(b.key)) - Number(changedColumns.has(a.key)) ||
      (reached.get(b.key) ?? 0) - (reached.get(a.key) ?? 0) ||
      compareIds(a.label, b.label) ||
      compareIds(a.key, b.key),
  )
  const groups = new Map<string, ReachRow[]>()
  for (const entry of rows.toSorted((a, b) => compareIds(a.label, b.label) || compareIds(a.id, b.id))) {
    groups.set(entry.kind, [...(groups.get(entry.kind) ?? []), entry])
  }
  return {columns: ordered, groups: [...groups].toSorted(([a], [b]) => compareIds(a, b))}
}
