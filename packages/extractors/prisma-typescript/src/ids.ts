// The IDs @githubnext/projections-prisma gives what it adds: the same as prisma-schema's (packages/extractors/prisma), so a project
// that moves from Prisma 7 to Prisma 8 keeps its tables', columns' and constraints' identities where they are the same.
import {HEX_RADIX} from './constants.ts'
import type {Contract} from './contract.ts'

/** A value percent-encoded as an ID part, as the Rust SDK's `percent` does: unreserved bytes kept, the rest `%XX`. */
export function percent(value: string): string {
  let result = ''
  for (const byte of new TextEncoder().encode(value)) {
    const character = String.fromCharCode(byte)
    result += /^[\w\-.!~*'()]$/u.test(character) ? character : `%${byte.toString(HEX_RADIX).toUpperCase().padStart(2, '0')}`
  }
  return result
}

/** An ID: its kind, then its parts, each percent-encoded, joined by `/`. */
export function itemId(kind: string, ...parts: readonly string[]): string {
  return `${kind}:${parts.map(percent).join('/')}`
}

/** An ordered list of names as one ID part, as the Rust SDK's `stable` writes an array of strings. */
export function columnsKey(columns: readonly string[]): string {
  return `[${columns.map(column => JSON.stringify(column)).join(',')}]`
}

const everyNamespace = new WeakSet<Contract>()

/**
 * Name every database schema in `contract`'s IDs and data, the default one included (`table:public/User`), as
 * prisma-schema does for a Prisma 7 model that declares `@@schema("public")`. The contract can't tell that from the
 * default, so a project that moved from a multi-schema Prisma 7 schema asks for it (`inputs.namespaces: "all"`).
 */
export function nameEveryNamespace(contract: Contract): Contract {
  everyNamespace.add(contract)
  return contract
}

/** The schema each target's database uses when a model names none: it is left out of IDs, as prisma-schema does. */
const DEFAULT_NAMESPACES: Readonly<Record<string, string>> = {postgres: 'public'}

/** The namespaces Prisma 8 binds late, to the database's default schema: `unbound`, and `__unbound__` as earlier releases spell it. */
export const UNBOUND: readonly string[] = ['unbound', '__unbound__']

/**
 * The database schema an item's ID and data name, or `null` for the target's default one (PostgreSQL's `public`, the
 * late-bound namespace (`UNBOUND`), or the only namespace of a contract for a target without schemas), as prisma-schema
 * leaves out a model's schema unless the model names one. A contract given to `nameEveryNamespace` names every one, the
 * late-bound namespace as the target's default (`public`).
 */
export function namespaceOf(contract: Contract, namespaceId: string): string | null {
  const unbound = UNBOUND.includes(namespaceId)
  if (everyNamespace.has(contract)) return unbound ? (DEFAULT_NAMESPACES[contract.target] ?? namespaceId) : namespaceId
  if (unbound) return null
  const fallback = DEFAULT_NAMESPACES[contract.target]
  if (fallback !== undefined) return namespaceId === fallback ? null : namespaceId
  return Object.keys(contract.storage.namespaces).length === 1 ? null : namespaceId
}

/** The ID of a table, by its database schema and name. */
export function tableId(contract: Contract, namespaceId: string, table: string): string {
  return itemId('table', namespaceOf(contract, namespaceId) ?? '', table)
}

/** The ID of a table's column. */
export function columnId(contract: Contract, namespaceId: string, table: string, column: string): string {
  return itemId('column', tableId(contract, namespaceId, table), column)
}

/** The ID of an enum (a value set or a database enum type), by its database schema, when not the default, and name. */
export function enumId(contract: Contract, namespaceId: string, name: string): string {
  const namespace = namespaceOf(contract, namespaceId)
  return namespace === null ? itemId('enum', name) : itemId('enum', namespace, name)
}

/** A relationship's ID: its kind, its ends and what tells it apart from another between them, as prisma-schema's. */
export function relationshipId(kind: string, from: string, to: string, discriminator = ''): string {
  return itemId(kind, from, to, discriminator)
}
