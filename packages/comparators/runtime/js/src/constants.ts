// The comparator runtime's sizes and limits, and the numbers of the WebAssembly binary format it reads, named once.
//
// The comparator Worker loads abi.js, execute.js, worker-entry.js and constants/worker.js only (hosts serve exactly
// those files to it), so its numbers are named in constants/worker.ts; everything here is read on the main thread or in
// Node.

// Host options (host.ts, node.ts)

/** The largest `maxInputBytes` accepted: 2^31 − 1, the largest length `projections_alloc(i32)` can be asked for. */
export const maxInputBytesOption = 0x7fff_ffff
/** The largest `maxOutputBytes` accepted: 2^32 − 1, the largest length the packed result's 32-bit half can report. */
export const maxOutputBytesOption = 0xffff_ffff
/** Bytes the native rules runner may write beyond the output cap: its `{"ok": …, "result": …}` envelope around the output. */
export const runnerEnvelopeBytes = 1024

// Rules comparators (rules.ts)

/** The radix a digest's bytes are written in: hexadecimal. */
export const hexRadix = 16
/**
 * The largest input a comparison grows its bounds for, as the Rust runtime's `Limits::for_input` does: two
 * extractions at the Engine's 128 MiB ceiling, and 64 MiB more.
 */
export const maxScaledInputBytes = 320 * 1024 * 1024
/** The largest output a grown comparison may return. */
export const maxScaledOutputBytes = 256 * 1024 * 1024
/**
 * Linear memory a comparison gets per byte of input, as the Rust runtime's `MEMORY_PER_INPUT_BYTE`: a comparator holds
 * an extraction's parsed JSON and its typed model, so it peaks at up to about 15 times its input.
 */
export const memoryPerInputByte = 24
/** Rules files whose checks `cachedChecks` keeps by default, the least recently used dropped first. */
export const checkCacheCapacity = 64

// Module checks (module-check/)

/** Imports a `forbidden-import` error names before `…`. */
export const listedImports = 5

// The WebAssembly binary format (WebAssembly core specification, chapter 5), as far as the checks read it.

/** A module's preamble: the magic `\0asm`, then version 1 as a little-endian 32-bit number. */
export const wasmPreamble = [0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00] as const
/** The IDs of the sections the checks read; the others are skipped. */
export const wasmSection = {type: 1, import: 2, function: 3, memory: 5, export: 7} as const
/** What an import is, by its kind byte. */
export const wasmImportKind = {function: 0x00, table: 0x01, memory: 0x02, global: 0x03, tag: 0x04} as const
/** The byte that starts a function type in the type section. */
export const wasmFunctionType = 0x60
/** Value types by their byte. */
export const wasmValueTypes: Record<number, string> = {
  0x7f: 'i32',
  0x7e: 'i64',
  0x7d: 'f32',
  0x7c: 'f64',
  0x7b: 'v128',
  0x70: 'funcref',
  0x6f: 'externref',
}
/** `(ref null <heap type>)`: a typed reference, followed by its heap type. */
export const wasmRefNull = 0x63
/** `(ref <heap type>)`: a non-null typed reference, followed by its heap type. */
export const wasmRef = 0x64
/** The limits flag for a declared maximum. */
export const limitsHasMaximum = 0x01
/** The limits flag for a 64-bit memory (memory64). */
export const limitsMemory64 = 0x04
/** The limits flag for a custom page size, which is followed by its log2 (custom-page-sizes). */
export const limitsCustomPageSize = 0x08
/** The most bytes a LEB128 integer of up to 64 bits takes: 7 bits each. */
export const leb128MaxBytes = 10
/** The bits of a LEB128 byte that carry the value. */
export const leb128Payload = 0x7f
/** The bit of a LEB128 byte that says another byte follows. */
export const leb128Continues = 0x80
/** What each LEB128 byte's payload is worth relative to the one before: 2^7, multiplied so values past 2^31 stay exact. */
export const leb128Radix = 128

/** The most starts `launch` keeps in its record: the oldest go first, so a long-lived process's record stays bounded. */
export const maxStarted = 500
