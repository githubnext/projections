// The default build's primary keys, unique constraints and indexes.
import type {ContractJson, Index, IndexColumn, Key} from './contract.ts'
import {columnId, columnsKey, itemId, tableId} from './ids.ts'
import {add, connect, tables, type ContractContext} from './items.ts'

/** What a key or index is in the extraction: a primary key, a unique constraint or an index. */
export type KeyKind = 'primary-key' | 'unique' | 'index'

/** Prisma's spelling of an index's access method, as prisma-schema writes it; the contract writes it in lowercase. */
const ALGORITHMS: Readonly<Record<string, string>> = {
  btree: 'BTree',
  hash: 'Hash',
  gist: 'Gist',
  gin: 'Gin',
  spgist: 'SpGist',
  brin: 'Brin',
}

/** The contract's index type for a full-text index, which isn't an access method. */
const FULL_TEXT = 'fullText'

/** The suffix of the name Prisma gives a key that names none: `users_pkey`, `users_email_key`, `users_email_idx`. */
const DEFAULT_SUFFIXES: Readonly<Record<KeyKind, string>> = {'primary-key': 'pkey', unique: 'key', index: 'idx'}

/**
 * Whether `name` is the one Prisma gives a key the schema names none for, so the key is identified by its columns, as
 * prisma-schema identifies an unnamed one: Prisma 7's convention (`<table>_<columns>_<suffix>`), or a name Prisma 8
 * generated (it records the prefix it hashed).
 */
export function isDefaultName(table: string, key: Key | Index, kind: KeyKind): boolean {
  if ('prefix' in key) return true
  const parts = kind === 'primary-key' ? [table] : [table, ...columnNames(key)]
  return key.name === `${parts.join('_')}_${DEFAULT_SUFFIXES[kind]}`
}

/** The names of the columns a key or index is on, in order, whether or not an index column gives an order; none for an expression index. */
export function columnNames(key: Key | Index): string[] {
  return (key.columns ?? []).map(columnName)
}

/**
 * The order an index column gives, as prisma-schema writes a field's `sortOrder` (`asc`, `desc`), followed by Prisma
 * 8's nulls placement when it gives one, as sql-ddl writes it (`desc nulls last`, `nulls first`). `undefined` for a
 * column that gives neither.
 */
export function sortOrder(column: IndexColumn): string | undefined {
  if (typeof column === 'string') return undefined
  const parts: string[] = []
  if (column.direction !== undefined) parts.push(column.direction)
  if (column.nulls !== undefined) parts.push(`nulls ${column.nulls}`)
  if (parts.length === 0) return undefined
  return parts.join(' ')
}

/** A column's name, whether or not it gives an order. */
function columnName(column: IndexColumn): string {
  return typeof column === 'string' ? column : column.name
}

/** A column with its order after its name (`placed_at desc nulls last`), or its name when it gives none. */
function orderedColumn(column: IndexColumn): string {
  const order = sortOrder(column)
  if (order === undefined) return columnName(column)
  return `${columnName(column)} ${order}`
}

/** A field of a key's `data.fields`: the column's name, and its `sortOrder` when the index gives one. */
function field(column: IndexColumn): Record<string, ContractJson> {
  const name = columnName(column)
  const order = sortOrder(column)
  if (order === undefined) return {name}
  return {name, sortOrder: order}
}

/**
 * What an index Prisma 8 named itself has besides its columns, which Prisma keeps apart from another on the same
 * columns: its access method (` using hash`) and its predicate (` where deleted_at IS NULL`), in that order, each only
 * when the index has it.
 */
export function qualifiers(index: Index): string {
  let result = ''
  if (index.type !== undefined) result += ` using ${index.type}`
  if (index.where !== undefined) result += ` where ${index.where}`
  return result
}

/**
 * What identifies an index Prisma 8 named itself (one with a `prefix`), always, whatever else the table has: its
 * columns, each with its order when it gives one (`["placed_at desc nulls last"]`), or an expression index's prefix
 * (the name the schema gave it, which stays the same when its SQL changes), then its qualifiers
 * (`["slug"] using hash`, `["email"] where deleted_at IS NULL`). An index with none of these is identified by its
 * columns alone, as prisma-schema identifies one.
 */
export function generatedIdentity(index: Index): string {
  const base = index.columns === undefined ? (index.prefix ?? index.name ?? '') : columnsKey(index.columns.map(orderedColumn))
  return `${base}${qualifiers(index)}`
}

/**
 * What identifies a key in its ID, after its table and kind. An index Prisma 8 named itself: its `generatedIdentity`.
 * Any other key as prisma-schema identifies it: the name the schema gave it, or its column names when it has Prisma
 * 7's conventional name (`posts_slug_idx`), whatever order, access method or predicate it has, since Prisma 7 refuses
 * two keys with one name. So a contract `prisma7Schema` emits gives prisma-schema's IDs.
 */
export function keyIdentity(table: string, key: Key | Index, kind: KeyKind): string {
  if ('prefix' in key) return generatedIdentity(key)
  if (key.name !== undefined && isNamedBySchema(table, key, kind)) return key.name
  return columnsKey(columnNames(key))
}

/**
 * Whether a key's name is the one the schema gave it (`map:`), not one Prisma generated: Prisma 8's (it records the
 * prefix it hashed) or Prisma 7's conventional one for its columns.
 */
function isNamedBySchema(table: string, key: Key | Index, kind: KeyKind): boolean {
  if ('prefix' in key || key.name === undefined) return false
  return key.columns === undefined || !isDefaultName(table, key, kind)
}

/**
 * A key's label: the name the schema gave it; for an index Prisma 8 named itself, its kind, its columns with their
 * orders (or its SQL) and its qualifiers (`index (placed_at desc) using btree`); otherwise its kind and column names.
 */
function keyLabel(table: string, key: Key | Index, kind: KeyKind): string {
  if (key.name !== undefined && isNamedBySchema(table, key, kind)) return key.name
  if ('prefix' in key) {
    const shown = key.columns === undefined ? (key.expression ?? key.prefix) : key.columns.map(orderedColumn).join(', ')
    return `${kind} (${shown})${qualifiers(key)}`
  }
  return `${kind} (${columnNames(key).join(', ')})`
}

function addKey(context: ContractContext, namespaceId: string, table: string, key: Key | Index, kind: KeyKind): void {
  const {contract} = context.analysis
  const owner = tableId(contract, namespaceId, table)
  const identity = itemId('constraint', owner, kind, keyIdentity(table, key, kind))
  const data: Record<string, ContractJson> = {table: owner, type: kind}
  const method = (key as Index).type
  if (method !== undefined && method !== FULL_TEXT) data.algorithm = ALGORITHMS[method] ?? method
  if (kind === 'index') data.indexType = method === FULL_TEXT ? 'fulltext' : 'normal'
  data.fields = (key.columns ?? []).map(field)
  const {expression, where} = key as Index
  if (expression !== undefined) data.expression = expression
  if (where !== undefined) data.where = where
  data.databaseName = key.name ?? null
  const constraint = add(context, {id: identity, kind: 'constraint', label: keyLabel(table, key, kind), data})
  connect(context, 'contains', owner, constraint)
  for (const column of columnNames(key)) connect(context, 'constrains', constraint, columnId(contract, namespaceId, table, column))
}

/** Adds each table's primary key, unique constraints and indexes; a unique index is a unique constraint. */
export function addKeys(context: ContractContext): void {
  for (const [namespaceId, name, table] of tables(context.analysis.contract)) {
    if (table.primaryKey) addKey(context, namespaceId, name, table.primaryKey, 'primary-key')
    for (const unique of table.uniques ?? []) addKey(context, namespaceId, name, unique, 'unique')
    for (const index of table.indexes ?? []) addKey(context, namespaceId, name, index, index.unique ? 'unique' : 'index')
  }
}
