/** In 0.x, a member's parent path is [tables, table name, member group]. */
export const MEMBER_DEPTH = 3

/** The most bytes PostgreSQL keeps of an identifier (NAMEDATALEN - 1); it cuts a longer one at a character boundary. */
export const POSTGRES_IDENTIFIER_BYTES = 63

/** The most UTF-16 code units drizzle-kit lets a name it makes have (its reading of PostgreSQL's limit). */
export const DRIZZLE_NAME_LIMIT = 63

/** drizzle-kit 1.0 starts a shortened foreign key name with its table's name when the table's is shorter than this. */
export const DRIZZLE_TABLE_PREFIX_LIMIT = 45

/** The characters in the hash drizzle-kit 1.0 puts in a shortened name. */
export const DRIZZLE_HASH_LENGTH = 12

/** The multiplier of drizzle-kit 1.0's polynomial name hash. */
export const DRIZZLE_HASH_MULTIPLIER = 53n

/**
 * The Node.js releases Drizzle Kit 1.0.0-rc.6 runs on, as its `engines` says (`^20.19.0 || >=22.12.0`): each entry is a
 * major version and its lowest minor, and every major above the last entry runs too. Node.js 21 is in none.
 */
export const SUPPORTED_NODE: readonly (readonly [major: number, minor: number])[] = [
  [20, 19],
  [22, 12],
]
