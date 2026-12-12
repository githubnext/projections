// What each entry point reaches: the rows and columns of the architecture's reach view. A request flow says where each
// entry point's flows leave the module as `reaches` relationships to `boundary` entities (an outside system, called or
// written); a module without them still lists, in `metadata.reaches`, the systems each route reaches.
import type {Entity, Extraction, Relationship} from '@githubnext/projections-schemas'
import type {EntityChange} from '@githubnext/projections-renderer-sdk/presentation'
import {compareIds, type ChangeClassification, type ComparisonModel} from '@githubnext/projections-renderer-kit'

/** The relationship kind that says an entry point's flows reach a boundary, and the boundaries' entity kind. */
export const reachKind = 'reaches'
export const boundaryKind = 'boundary'

/** One column: an outside system, called or written (a boundary entity), or a system `metadata.reaches` names. */
export interface ReachColumn {
  key: string
  label: string
  change: ChangeClassification
}

/** One cell: whether the entry point gained, lost or kept that reach, and the relationship that says so, if one does. */
export interface ReachCell {
  change: ChangeClassification
  id?: string
}

/** One row: an entry point, and its change in each column it reaches in either revision. */
export interface ReachRow {
  id: string
  label: string
  kind: string
  change: ChangeClassification
  cells: ReadonlyMap<string, ReachCell>
  /** Whether anything in the row changed: the entry point itself, or a column it reaches. */
  changed: boolean
}

export interface ReachTable {
  columns: readonly ReachColumn[]
  /** The rows by entry point kind, the kinds and rows in ID order. */
  groups: readonly (readonly [string, readonly ReachRow[]])[]
}

/** A cell's change, from whether the entry point reaches it before and after: one of the two always does. */
const presence = (before: boolean, after: boolean): ChangeClassification => {
  if (before && after) return 'unchanged'
  return after ? 'added' : 'removed'
}

const shown = <T>(row: EntityChange<T> | undefined): T | undefined => row?.after ?? row?.before

const isRecord = (value: unknown): value is Record<string, unknown> => typeof value === 'object' && value !== null && !Array.isArray(value)

/** A row's change as a column or row heading draws it: added, removed, or unchanged (a modified item stays in place). */
function headingChange(row: EntityChange<unknown> | undefined): ChangeClassification {
  if (row?.status === 'added' || row?.status === 'removed') return row.status
  return 'unchanged'
}

/**
 * The reach table, or undefined when the document says nothing of reach. A comparison's cell is added or removed when
 * the entry point gained or lost that reach; a `reaches` relationship's `via` and `path` are its explanation, so a
 * change to them alone isn't one.
 */
export function reachTable(model: ComparisonModel): ReachTable | undefined {
  return fromRelationships(model) ?? fromMetadata(model)
}

function fromRelationships(model: ComparisonModel): ReachTable | undefined {
  const entities = new Map(model.entities.map(row => [row.id, row]))
  const reaches = new Map<string, Map<string, {before: boolean; after: boolean; id: string}>>()
  for (const row of model.relationships) {
    for (const side of ['before', 'after'] as const) {
      const relationship: Relationship | undefined = row[side]
      if (relationship?.kind !== reachKind) continue
      const from = model.entityRow[side].get(relationship.from)
      const to = model.entityRow[side].get(relationship.to)
      if (from === undefined || to === undefined || shown(entities.get(to))?.kind !== boundaryKind) continue
      const cells = reaches.get(from) ?? new Map<string, {before: boolean; after: boolean; id: string}>()
      const cell = cells.get(to) ?? {before: false, after: false, id: row.id}
      cell[side] = true
      cells.set(to, cell)
      reaches.set(from, cells)
    }
  }
  if (!reaches.size) return undefined
  const columns = [...new Set([...reaches.values()].flatMap(cells => [...cells.keys()]))].flatMap(id => {
    const entity = shown(entities.get(id))
    return entity ? [{key: id, label: entity.label, change: headingChange(entities.get(id))}] : []
  })
  const rows = [...reaches].flatMap(([id, cells]) => {
    const entity = shown(entities.get(id))
    if (!entity) return []
    const changes = new Map([...cells].map(([column, cell]) => [column, {change: presence(cell.before, cell.after), id: cell.id}]))
    return [reachRow(id, entity, headingChange(entities.get(id)), changes)]
  })
  return table(columns, rows)
}

/**
 * The systems a module without `reaches` relationships lists for each route, in `metadata.reaches`, by the route's ID
 * in its own revision: a route matched across a rename is one row. A comparison whose Before lists nothing reached
 * nothing then; one revision has only its own.
 */
function fromMetadata(model: ComparisonModel): ReachTable | undefined {
  const listed = (extraction: Extraction) => {
    const metadata: unknown = extraction.metadata
    return isRecord(metadata) && isRecord(metadata.reaches) ? metadata.reaches : undefined
  }
  const after = listed(model.after)
  const before = model.mode === 'comparison' ? listed(model.before) : after
  if (!after && !before) return undefined
  const systems = (listing: Record<string, unknown> | undefined, id: string | undefined) => {
    const value = id === undefined ? undefined : listing?.[id]
    return new Set(Array.isArray(value) ? value.filter((name): name is string => typeof name === 'string') : [])
  }
  const rows: ReachRow[] = []
  const names = new Set<string>()
  for (const entry of model.entities) {
    const entity = shown(entry)
    const was = systems(before, entry.before?.id)
    const now = systems(after, entry.after?.id)
    if (!entity || (!was.size && !now.size)) continue
    const cells = new Map<string, ReachCell>()
    for (const name of new Set([...was, ...now])) {
      names.add(name)
      cells.set(name, {change: presence(was.has(name), now.has(name))})
    }
    rows.push(reachRow(entry.id, entity, headingChange(entry), cells))
  }
  if (!rows.length) return undefined
  return table(
    [...names].map(name => ({key: name, label: name, change: 'unchanged' as const})),
    rows,
  )
}

/**
 * The table as one revision of a comparison draws it (`side`, the SDK's `comparisonSide`): Before without what arrives,
 * After without what leaves, each keeping its marks. The diff draws both.
 */
export function reachOnSide(reach: ReachTable, side: 'diff' | 'before' | 'after'): ReachTable {
  if (side === 'diff') return reach
  const absent: ChangeClassification = side === 'before' ? 'added' : 'removed'
  const groups = reach.groups.flatMap(([kind, rows]) => {
    const kept = rows
      .filter(row => row.change !== absent)
      .map(row => ({...row, cells: new Map([...row.cells].filter(([, cell]) => cell.change !== absent))}))
    return kept.length ? [[kind, kept] as const] : []
  })
  return {columns: reach.columns.filter(column => column.change !== absent), groups}
}

function reachRow(id: string, entity: Entity, change: ChangeClassification, cells: ReadonlyMap<string, ReachCell>): ReachRow {
  const changed = change !== 'unchanged' || [...cells.values()].some(cell => cell.change !== 'unchanged')
  return {id, label: entity.label, kind: entity.kind, change, cells, changed}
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
