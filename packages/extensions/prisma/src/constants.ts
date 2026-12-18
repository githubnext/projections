/** The newest `contract.json` format version this library reads (Prisma 8's `formatVersion`). */
export const NEWEST_FORMAT_VERSION = 1

/** The largest contract file it reads, in bytes: a contract for thousands of tables stays far below it. */
export const MAX_CONTRACT_BYTES = 32 * 1024 * 1024

/** How long `prisma contract emit` may run before the extraction fails, in milliseconds. */
export const EMIT_TIMEOUT_MS = 120_000

/** The most bytes of the emit command's output kept for its failure message. */
export const MAX_EMIT_OUTPUT_BYTES = 64 * 1024

/** The base a percent-encoded byte is written in. */
export const HEX_RADIX = 16
