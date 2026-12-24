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
  return (key.columns ?? []).map(column => (typeof column === 'string' ? column : column.name))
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

/** A field of a key's `data.fields`: the column's name, and its `sortOrder` when the index gives one. */
function field(column: IndexColumn): Record<string, ContractJson> {
  const name = typeof column === 'string' ? column : column.name
  const order = sortOrder(column)
  if (order === undefined) return {name}
  return {name, sortOrder: order}
}

/**
 * What identifies a key the schema names none for: its columns, as prisma-schema identifies one. An expression index
 * has none, so it is identified by the name the schema gave it (its `prefix`), which stays the same when its SQL changes.
 */
function unnamedIdentity(key: Key | Index): string {
  if (key.columns !== undefined) return columnsKey(columnNames(key))
  return ('prefix' in key ? key.prefix : undefined) ?? key.name ?? ''
}

/** A key's label: its name when the schema named it, otherwise its kind and its columns, or an expression index's SQL. */
function keyLabel(key: Key | Index, kind: KeyKind, name: string | null): string {
  if (name !== null) return name
  if (key.columns === undefined && 'expression' in key) return `${kind} (${key.expression})`
  return `${kind} (${columnNames(key).join(', ')})`
}

function addKey(context: ContractContext, namespaceId: string, table: string, key: Key | Index, kind: KeyKind): void {
  const {contract} = context.analysis
  const owner = tableId(contract, namespaceId, table)
  const name = key.name ?? null
  const named = name !== null && !isDefaultName(table, key, kind)
  const identity = itemId('constraint', owner, kind, named ? name : unnamedIdentity(key))
  const data: Record<string, ContractJson> = {table: owner, type: kind}
  const method = (key as Index).type
  if (method !== undefined && method !== FULL_TEXT) data.algorithm = ALGORITHMS[method] ?? method
  if (kind === 'index') data.indexType = method === FULL_TEXT ? 'fulltext' : 'normal'
  data.fields = (key.columns ?? []).map(field)
  const {expression} = key as Index
  if (expression !== undefined) data.expression = expression
  data.databaseName = name
  const label = keyLabel(key, kind, named ? name : null)
  const constraint = add(context, {id: identity, kind: 'constraint', label, data})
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
