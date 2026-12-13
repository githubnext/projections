// What one revision of a document says its entry points reach: its `reaches` relationships to `boundary` entities
// (`data.system`, `data.write`), else the routes its `metadata.reaches` lists, by entry point row (see `reachTable`).
import type {Extraction} from '@githubnext/projections-schemas'
import type {ComparisonModel} from '@githubnext/projections-renderer-kit'

/** The relationship kind that says an entry point's flows reach a boundary, and the boundaries' entity kind. */
export const reachKind = 'reaches'
export const boundaryKind = 'boundary'

export type Side = 'before' | 'after'

/** What one entry point reaches in one revision: each system, whether it writes to it, and the relationship saying so. */
/** One system an entry point reaches: whether it writes to it (unknown from metadata), and the relationship saying so. */
export interface Reach {
  write?: boolean
  id?: string
}

export type Reached = Map<string, Reach>

const isRecord = (value: unknown): value is Record<string, unknown> => typeof value === 'object' && value !== null && !Array.isArray(value)

/** What `side` says its entry points reach, by entry point row: from its `reaches` relationships, else its metadata. */
export function reachedOn(model: ComparisonModel, side: Side): Map<string, Reached> | undefined {
  const extraction: Extraction = model[side]
  const rowOf = model.entityRow[side]
  const entities = new Map(extraction.entities.map(entity => [entity.id, entity]))
  const relationshipRow = new Map(model.relationships.flatMap(row => (row[side] ? [[row[side].id, row.id] as const] : [])))
  const found = new Map<string, Reached>()
  for (const relationship of extraction.relationships) {
    const boundary = entities.get(relationship.to)
    const from = rowOf.get(relationship.from)
    if (relationship.kind !== reachKind || boundary?.kind !== boundaryKind || from === undefined) continue
    const data = isRecord(boundary.data) ? boundary.data : {}
    const system = typeof data.system === 'string' ? data.system : boundary.label
    const write = data.write === true
    const reached = found.get(from) ?? new Map<string, Reach>()
    const known = reached.get(system)
    const id = relationshipRow.get(relationship.id)
    // A write says more than a call, so the cell is its relationship.
    const chosen = write || known?.id === undefined ? id : known.id
    reached.set(system, {write: write || known?.write === true, ...(chosen === undefined ? {} : {id: chosen})})
    found.set(from, reached)
  }
  if (found.size) return found
  const metadata: unknown = extraction.metadata
  if (!isRecord(metadata) || !isRecord(metadata.reaches)) return undefined
  // Listed by the route's ID in this revision; a route listed as reaching nothing is still a row.
  for (const [route, systems] of Object.entries(metadata.reaches)) {
    const row = rowOf.get(route)
    if (row === undefined || !Array.isArray(systems)) continue
    found.set(row, new Map(systems.filter((name): name is string => typeof name === 'string').map(name => [name, {}] as const)))
  }
  return found
}
