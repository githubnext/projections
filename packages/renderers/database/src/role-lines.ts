// The key roles a column gains or loses, said under its row in the diff.
import type {ChangeLine} from './change-lines.js'
import type {SchemaColumnRole, SchemaModel, SchemaState} from './schema.js'

/** Whether a column role includes a primary or a foreign key. */
const primaryRole = (role: SchemaColumnRole | undefined) => role === 'pk' || role === 'pk-fk'
const foreignRole = (role: SchemaColumnRole | undefined) => role === 'fk' || role === 'pk-fk'

/**
 * The key roles a column gains or loses between two revisions, in words: `Now a foreign key to Order`, `No longer a
 * foreign key to Order`, `Now the primary key`, `No longer part of the primary key`.
 */
export function roleChanges(
  column: string,
  before: SchemaModel,
  after: SchemaModel,
  states: {before: SchemaState; after: SchemaState},
): ChangeLine[] {
  const was = before.roles.get(column),
    now = after.roles.get(column)
  const lines: ChangeLine[] = []
  const target = (model: SchemaModel, state: SchemaState) => {
    const link = model.links.find(found => found.dependentColumn === column && found.type === undefined)
    const label = link && state.entities.get(link.principal)?.label
    return label ? ` to ${label}` : ''
  }
  // A single-column primary key is the table's primary key; a column of a composite one is part of it.
  const primary = (model: SchemaModel) => (model.markers.get(column)?.label === 'PK' ? 'the primary key' : 'part of the primary key')
  if (!primaryRole(was) && primaryRole(now)) lines.push({key: 'role', word: `Now ${primary(after)}`})
  if (primaryRole(was) && !primaryRole(now)) lines.push({key: 'role', word: `No longer ${primary(before)}`})
  if (!foreignRole(was) && foreignRole(now)) lines.push({key: 'role', word: `Now a foreign key${target(after, states.after)}`})
  if (foreignRole(was) && !foreignRole(now)) lines.push({key: 'role', word: `No longer a foreign key${target(before, states.before)}`})
  return lines
}
