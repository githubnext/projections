// The numbers the comparator Worker's modules read (worker-entry.js, execute.js and abi.js), named once. Hosts serve
// exactly those modules and this one (constants/worker.js) to the Worker, so it imports nothing.

/** Bytes in a mebibyte. */
export const bytesPerMebibyte = 1024 * 1024
/** A WebAssembly memory page, in bytes: 64 KiB. */
export const wasmPageBytes = 65_536

/** The default wall-clock deadline for one comparator run, and the longest an option may set (10 minutes), in ms. */
export const runDeadlineMs = {default: 30_000, max: 600_000} as const
/**
 * The default memory cap, in pages (4096 pages, 256 MiB), and the largest an option may set (65536 pages, the whole
 * 4 GiB of 32-bit memory).
 */
export const memoryPages = {default: 4096, max: 65_536} as const
/** The default caps on a run's encoded input and on the comparator's output, in mebibytes. */
export const ioMebibytes = {input: 32, output: 32} as const

/**
 * `projections_compare`'s packed result: one 64-bit integer with the output's pointer in the high half and its length
 * in the low half. Shift by `packedHalfBits` for the pointer and mask with `packedLowMask` for the length.
 */
export const packedResultBits = 64
export const packedHalfBits = 32n
export const packedLowMask = 0xffff_ffffn
