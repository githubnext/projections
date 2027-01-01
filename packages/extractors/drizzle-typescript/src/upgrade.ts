import {up} from 'drizzle-kit/api-postgres'
import {isObject, type Fields} from './json.ts'

/** Each foreign key's own object in a 0.x table's map, given its name by `rename`. */
function renameForeignKeys(tables: unknown, rename: (name: string) => string): unknown {
  if (!isObject(tables)) return tables
  return Object.fromEntries(
    Object.entries(tables).map(([key, table]) => {
      if (!isObject(table) || !isObject(table.foreignKeys)) return [key, table]
      const foreignKeys = Object.entries(table.foreignKeys).map(([fk, item]): [string, unknown] => {
        if (!isObject(item) || typeof item.name !== 'string') return [fk, item]
        return [fk, {...item, name: rename(item.name)}]
      })
      return [key, {...table, foreignKeys: Object.fromEntries(foreignKeys)}]
    }),
  )
}

/**
 * The DDL rows of a PostgreSQL 0.x snapshot, upgraded by drizzle-kit's `up()` with each foreign key keeping its whole
 * name. `up()` cuts a name to 63 characters and keeps one key per table and name, so keys whose names share their first
 * 63 characters would collapse into one. Each goes through under a short placeholder of its own instead.
 */
export function upgrade(json: Fields): unknown[] {
  const names: string[] = []
  const tables = renameForeignKeys(json.tables, name => String(names.push(name) - 1))
  const {snapshot} = up({...json, tables})
  return snapshot.ddl.map((row: unknown) => {
    if (!isObject(row) || row.entityType !== 'fks' || typeof row.name !== 'string') return row
    return {...row, name: names[Number(row.name)] ?? row.name}
  })
}
