// The default build's primary keys, unique constraints and indexes.
import type {ContractJson, Index, Key} from './contract.ts'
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
  const parts = kind === 'primary-key' ? [table] : [table, ...key.columns]
  return key.name === `${parts.join('_')}_${DEFAULT_SUFFIXES[kind]}`
}

function addKey(context: ContractContext, namespaceId: string, table: string, key: Key | Index, kind: KeyKind): void {
  const {contract} = context.analysis
  const owner = tableId(contract, namespaceId, table)
  const name = key.name ?? null
  const named = name !== null && !isDefaultName(table, key, kind)
  const identity = itemId('constraint', owner, kind, named ? name : columnsKey(key.columns))
  const data: Record<string, ContractJson> = {table: owner, type: kind}
  const method = (key as Index).type
  if (method !== undefined && method !== FULL_TEXT) data.algorithm = ALGORITHMS[method] ?? method
  if (kind === 'index') data.indexType = method === FULL_TEXT ? 'fulltext' : 'normal'
  data.fields = key.columns.map(column => ({name: column}))
  data.databaseName = name
  const label = named ? name : `${kind} (${key.columns.join(', ')})`
  const constraint = add(context, {id: identity, kind: 'constraint', label, data})
  connect(context, 'contains', owner, constraint)
  for (const column of key.columns) connect(context, 'constrains', constraint, columnId(contract, namespaceId, table, column))
}

/** Adds each table's primary key, unique constraints and indexes; a unique index is a unique constraint. */
export function addKeys(context: ContractContext): void {
  for (const [namespaceId, name, table] of tables(context.analysis.contract)) {
    if (table.primaryKey) addKey(context, namespaceId, name, table.primaryKey, 'primary-key')
    for (const unique of table.uniques ?? []) addKey(context, namespaceId, name, unique, 'unique')
    for (const index of table.indexes ?? []) addKey(context, namespaceId, name, index, index.unique ? 'unique' : 'index')
  }
}
