// The numbers the engine Worker's modules read (worker-entry.js, wasm-transport.js, comparator-transport.js and
// transport.js), named once. Hosts serve exactly those modules and this one (constants/worker.js) to the Worker, so it
// imports nothing.

/** Bytes in a kibibyte. */
export const bytesPerKibibyte = 1024
/** Bytes in a mebibyte, the unit the engine's byte limits are written and reported in. */
export const bytesPerMebibyte = 1024 * bytesPerKibibyte

/**
 * The engine's count and depth ceilings (`limits`): entities and relationships per extraction, and how deep extraction
 * JSON may nest, in levels with the root at depth 0. They match the Rust engine's.
 */
export const countLimits = {entities: 250_000, relationships: 500_000, extractionDepth: 50} as const
/**
 * The engine's byte ceilings (`limits`), in mebibytes: compact extraction JSON, a raw saved artifact (room for a
 * comparison of two extractions at their ceiling and 64 MiB more), one transport request and one response, and the
 * encoded input to the default comparator.
 */
export const byteLimitsMib = {extraction: 128, artifact: 320, request: 641, response: 384, comparatorInput: 320} as const

/** The radix a digest's bytes are written in: hexadecimal. */
export const hexRadix = 16

/**
 * A Wasm call's packed result: one 64-bit integer whose halves are a pointer and a length. Shift by `packedHalfBits`
 * for the high half and mask with `packedLowMask` for the low one; which half holds which is each ABI's own (the
 * engine's puts the pointer low, a comparator module's high).
 */
export const packedResultBits = 64
export const packedHalfBits = 32n
export const packedLowMask = 0xffff_ffffn
