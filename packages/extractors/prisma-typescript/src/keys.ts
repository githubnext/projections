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

/** A key's columns, by name, or with their orders when `ordered`. */
function shownColumns(key: Key | Index, ordered: boolean): string[] {
  return (key.columns ?? []).map(ordered ? orderedColumn : columnName)
}

/** Whether any of a key's columns gives an order. */
function isOrdered(key: Key | Index): boolean {
  return (key.columns ?? []).some(column => sortOrder(column) !== undefined)
}

/** A field of a key's `data.fields`: the column's name, and its `sortOrder` when the index gives one. */
function field(column: IndexColumn): Record<string, ContractJson> {
  const name = columnName(column)
  const order = sortOrder(column)
  if (order === undefined) return {name}
  return {name, sortOrder: order}
}

/**
 * What identifies a key the schema names none for: its columns, as prisma-schema identifies one, with their orders
 * when `ordered`. An expression index has none, so it is identified by the name the schema gave it (its `prefix`),
 * which stays the same when its SQL changes.
 */
function unnamedIdentity(key: Key | Index, ordered: boolean): string {
  if (key.columns !== undefined) return columnsKey(shownColumns(key, ordered))
  return ('prefix' in key ? key.prefix : undefined) ?? key.name ?? ''
}

/** A key's label: its name when the schema named it, otherwise its kind and its columns, or an expression index's SQL. */
function keyLabel(key: Key | Index, kind: KeyKind, name: string | null, ordered: boolean): string {
  if (name !== null) return name
  if (key.columns === undefined && 'expression' in key) return `${kind} (${key.expression})`
  return `${kind} (${shownColumns(key, ordered).join(', ')})`
}

/** A table's key or index, with what it is. */
type TableKey = readonly [key: Key | Index, kind: KeyKind]

/** Whether the schema named a key, so that its name identifies it. */
function isNamed(table: string, key: Key | Index, kind: KeyKind): boolean {
  return key.name !== undefined && !isDefaultName(table, key, kind)
}

/**
 * The column identities (`index/["placed_at"]`) more than one unnamed key of a table has: indexes on the same columns
 * in different orders, which Prisma keeps apart. Each of those that gives an order is identified with its orders.
 */
function sharedIdentities(table: string, keys: readonly TableKey[]): Set<string> {
  const seen = new Set<string>()
  const shared = new Set<string>()
  for (const [key, kind] of keys) {
    if (isNamed(table, key, kind)) continue
    const identity = `${kind}/${unnamedIdentity(key, false)}`
    if (seen.has(identity)) shared.add(identity)
    else seen.add(identity)
  }
  return shared
}

function addKey(context: ContractContext, namespaceId: string, table: string, [key, kind]: TableKey, shared: ReadonlySet<string>): void {
  const {contract} = context.analysis
  const owner = tableId(contract, namespaceId, table)
  const name = key.name ?? null
  const named = isNamed(table, key, kind)
  const ordered = !named && isOrdered(key) && shared.has(`${kind}/${unnamedIdentity(key, false)}`)
  const identity = itemId('constraint', owner, kind, named && name !== null ? name : unnamedIdentity(key, ordered))
  const data: Record<string, ContractJson> = {table: owner, type: kind}
  const method = (key as Index).type
  if (method !== undefined && method !== FULL_TEXT) data.algorithm = ALGORITHMS[method] ?? method
  if (kind === 'index') data.indexType = method === FULL_TEXT ? 'fulltext' : 'normal'
  data.fields = (key.columns ?? []).map(field)
  const {expression} = key as Index
  if (expression !== undefined) data.expression = expression
  data.databaseName = name
  const label = keyLabel(key, kind, named ? name : null, ordered)
  const constraint = add(context, {id: identity, kind: 'constraint', label, data})
  connect(context, 'contains', owner, constraint)
  for (const column of columnNames(key)) connect(context, 'constrains', constraint, columnId(contract, namespaceId, table, column))
}

/** Adds each table's primary key, unique constraints and indexes; a unique index is a unique constraint. */
export function addKeys(context: ContractContext): void {
  for (const [namespaceId, name, table] of tables(context.analysis.contract)) {
    const keys: TableKey[] = []
    if (table.primaryKey) keys.push([table.primaryKey, 'primary-key'])
    for (const unique of table.uniques ?? []) keys.push([unique, 'unique'])
    for (const index of table.indexes ?? []) keys.push([index, index.unique ? 'unique' : 'index'])
    const shared = sharedIdentities(name, keys)
    for (const key of keys) addKey(context, namespaceId, name, key, shared)
  }
}
