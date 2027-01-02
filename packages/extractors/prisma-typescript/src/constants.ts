/** The newest `contract.json` format version this library reads (Prisma 8's `formatVersion`). */
export const NEWEST_FORMAT_VERSION = 1

/** The largest contract file it reads, in bytes: a contract for thousands of tables stays far below it. */
export const MAX_CONTRACT_BYTES = 32 * 1024 * 1024

/** The largest pre-exported schema (`inputs.snapshot`) it reads, in bytes. */
export const MAX_SNAPSHOT_BYTES = 32 * 1024 * 1024

/** How long `prisma contract emit` may run before the extraction fails, in milliseconds. */
export const EMIT_TIMEOUT_MS = 120_000

/** The most bytes of the emit command's output kept for its failure message. */
export const MAX_EMIT_OUTPUT_BYTES = 64 * 1024

/** The longest data key or documentation tag name a tag convention takes, as a definition's conventions do. */
export const MAX_TAG_NAME_LENGTH = 128

/** The base a percent-encoded byte is written in. */
export const HEX_RADIX = 16

/** The bytes a Prisma 5 schema engine call returns its result in, on the engine's stack: four 32-bit words. */
export const ENGINE_STACK_BYTES = 16

/** The 32-bit words a schema engine call returns: the result's pointer and length, an error, and whether it failed. */
export const ENGINE_STACK_WORDS = 4

/** The bytes of one of those words. */
export const ENGINE_WORD_BYTES = 4

/** The object heap entries wasm-bindgen reserves before its constants (Prisma 5's engine). */
export const OBJECT_HEAP_RESERVED = 128

/** The constants wasm-bindgen keeps after the reserved entries: undefined, null, true and false. */
export const OBJECT_HEAP_CONSTANTS = 4
