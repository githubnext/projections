// The key roles a column gains or loses: said under its row in the diff, and the change whose step gives or takes them.
import type {ChangeLine} from './change-lines.js'
import type {SchemaColumnRole, SchemaModel, SchemaState} from './schema.js'

/** Whether a column role includes a primary or a foreign key. */
const primaryRole = (role: SchemaColumnRole | undefined) => role === 'pk' || role === 'pk-fk'
const foreignRole = (role: SchemaColumnRole | undefined) => role === 'fk' || role === 'pk-fk'

/** The rows of the card that holds a column, in one revision's model. */
const cardRows = (model: SchemaModel, column: string) => [...model.columns.values()].find(rows => rows.includes(column)) ?? []

/** A column's foreign-key link in one revision: the relationship that makes it a foreign key. */
const foreignLink = (model: SchemaModel, column: string) =>
  model.links.find(link => link.dependentColumn === column && link.type === undefined)

/** The primary key covering a column in one revision: its marker's constraint, else its table's primary-key row. */
function primaryKey(model: SchemaModel, column: string): string | undefined {
  const marked = model.markers.get(column)
  if (marked?.label === 'PK' && marked.key) return marked.key
  return cardRows(model, column).find(id => model.kinds.get(id) === 'key' && model.keyRows.get(id)?.marker === 'PK')
}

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
    const label = state.entities.get(foreignLink(model, column)?.principal ?? '')?.label
    return label ? ` to ${label}` : ''
  }
  // A table's only primary-key column is its primary key; a column of a composite key is part of it.
  const primary = (model: SchemaModel) =>
    cardRows(model, column).filter(id => primaryRole(model.roles.get(id))).length === 1 ? 'the primary key' : 'part of the primary key'
  if (!primaryRole(was) && primaryRole(now)) lines.push({key: 'role-primary', word: `Now ${primary(after)}`})
  if (primaryRole(was) && !primaryRole(now)) lines.push({key: 'role-primary', word: `No longer ${primary(before)}`})
  if (!foreignRole(was) && foreignRole(now)) lines.push({key: 'role-foreign', word: `Now a foreign key${target(after, states.after)}`})
  if (foreignRole(was) && !foreignRole(now)) {
    lines.push({key: 'role-foreign', word: `No longer a foreign key${target(before, states.before)}`})
  }
  return lines
}

/**
 * For a column that gains or loses a key role between two revisions, the ID of the change that gives or takes it (the
 * primary key, or the foreign key's relationship), whose comparison step the column's row follows; undefined when its
 * roles hold.
 */
export function roleSource(column: string, before: SchemaModel, after: SchemaModel): string | undefined {
  const was = before.roles.get(column),
    now = after.roles.get(column)
  if (primaryRole(was) !== primaryRole(now)) return primaryKey(primaryRole(now) ? after : before, column) ?? column
  if (foreignRole(was) !== foreignRole(now)) return foreignLink(foreignRole(now) ? after : before, column)?.relationship ?? column
  return undefined
}
