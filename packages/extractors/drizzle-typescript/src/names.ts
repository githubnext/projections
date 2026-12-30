import {
  DRIZZLE_HASH_LENGTH,
  DRIZZLE_HASH_MULTIPLIER,
  DRIZZLE_NAME_LIMIT,
  DRIZZLE_TABLE_PREFIX_LIMIT,
  POSTGRES_IDENTIFIER_BYTES,
} from './constants.ts'

const encoder = new TextEncoder()

/** The name PostgreSQL stores for `name`: its first 63 bytes, cut at a character boundary. */
export function postgresIdentifier(name: string): string {
  let bytes = 0
  let end = 0
  for (const character of name) {
    bytes += encoder.encode(character).length
    if (bytes > POSTGRES_IDENTIFIER_BYTES) break
    end += character.length
  }
  return name.slice(0, end)
}

const alphabet = '0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ'

/** drizzle-kit 1.0's `hash()`, the base-62 digest it puts in a name too long for PostgreSQL. */
function drizzleHash(input: string): string {
  const base = BigInt(alphabet.length)
  const modulus = base ** BigInt(DRIZZLE_HASH_LENGTH)
  let power = 1n
  let hash = 0n
  for (const character of input) {
    hash = (hash + BigInt(character.codePointAt(0) ?? 0) * power) % modulus
    power = (power * DRIZZLE_HASH_MULTIPLIER) % modulus
  }
  let digest = ''
  for (let place = 0; place < DRIZZLE_HASH_LENGTH; place++) {
    digest = `${alphabet[Number(hash % base)]}${digest}`
    hash /= base
  }
  return digest
}

/** drizzle-kit 1.0's own name for a PostgreSQL foreign key: `<table>_<columns>_<target>_<references>_fkey`, or a hash of it when that's too long. */
function drizzleForeignKeyName(table: string, columns: string[], tableTo: string, references: string[]): string {
  const desired = `${table}_${columns.join('_')}_${tableTo}_${references.join('_')}_fkey`
  if (desired.length <= DRIZZLE_NAME_LIMIT) return desired
  else if (table.length < DRIZZLE_TABLE_PREFIX_LIMIT) return `${table}_${drizzleHash(desired)}_fkey`
  else return `${drizzleHash(desired)}_fkey`
}

/** The names drizzle-kit gives a constraint itself: `<parts>_<suffix>`, also with an `fk_` prefix. */
export function defaultNames(parts: string[], suffixes: string[]): string[] {
  const stem = parts.join('_')
  return suffixes.flatMap(suffix => [stem + suffix, `fk_${stem}${suffix}`])
}

/**
 * The names a PostgreSQL foreign key gets from drizzle-kit: each default name whole, as PostgreSQL keeps it (63 bytes)
 * and as `drizzle-kit up` cuts it (63 characters), and 1.0's own name, which hashes one that's too long.
 */
export function postgresForeignKeyNames(table: string, columns: string[], tableTo: string, references: string[]): string[] {
  const names = defaultNames([table, ...columns, tableTo, ...references], ['_fk', '_fkey'])
  const cut = names.flatMap(name => [postgresIdentifier(name), name.slice(0, DRIZZLE_NAME_LIMIT)])
  return [...names, ...cut, drizzleForeignKeyName(table, columns, tableTo, references)]
}
