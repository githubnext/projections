import type {FrameLink, SchemaFrame} from './frame.js'
import {namedOf, qualifiedName} from './names.js'

/**
 * Each link's accessible name, from the names of the cards and columns it joins in this frame: in a schema grouped by
 * namespace, each card's whole name (`qualifiedName`), as its own accessible name says it, so two tables of one name in
 * different namespaces read apart (Ecto's `events` in `analytics` and `public`).
 */
export function linkNamer(frame: SchemaFrame) {
  const grouped = (frame.groups ?? []).length > 0
  const nameOf = (table: SchemaFrame['tables'][number]) => (grouped ? qualifiedName(namedOf(table.entity)) : table.entity.label)
  const labels = new Map(
    frame.tables.flatMap(table => [
      [table.change.id, nameOf(table)] as const,
      ...table.columns.map(column => [column.change.id, `${nameOf(table)}.${column.entity.label}`] as const),
    ]),
  )
  const name = (id: string) => labels.get(id) ?? id
  return (link: FrameLink): string => {
    if (link.type === 'enum') return `Column ${name(link.dependentColumn ?? link.dependent)} uses enum ${name(link.principal)}`
    if (link.type === 'many-to-many') return `Many-to-many relationship between ${name(link.dependent)} and ${name(link.principal)}`
    return (
      `Relationship from ${labels.get(link.dependentColumn ?? link.dependent) ?? labels.get(link.dependent) ?? link.dependent}` +
      ` to ${labels.get(link.principalColumn ?? link.principal) ?? labels.get(link.principal) ?? link.principal}`
    )
  }
}
