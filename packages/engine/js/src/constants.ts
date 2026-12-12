// The engine package's sizes, limits and timings, named once.

/** Bytes in a kibibyte. */
export const bytesPerKibibyte = 1024
/** Bytes in a mebibyte, the unit the engine's byte limits are written and reported in. */
export const bytesPerMebibyte = 1024 * bytesPerKibibyte

// Limits read outside the Worker. The Worker's modules (worker-entry.js, wasm-transport.js, comparator-transport.js and
// transport.js) import only each other, because hosts serve exactly those files to it, so `limits` and the SHA-256
// fallback in transport.ts keep their numbers there.

/**
 * The largest raw saved artifact `loadArtifact` accepts, in UTF-8 bytes: `limits.artifactBytes`, the Rust engine's
 * `MAX_JSON_BYTES`, room for a comparison of two extractions at their ceiling and 64 MiB more.
 */
export const artifactByteLimit = 320 * bytesPerMebibyte
/** How deep a value sent to the engine may nest, in levels: the Rust JSON parser's bound (`parse/json.rs`). */
export const transportDepthLimit = 64

// Native and Worker engines (native.ts, worker.ts)

/** How long one engine call may run before it fails, in milliseconds, when `timeoutMs` isn't given. */
export const defaultTimeoutMs = 30_000
/** The longest `timeoutMs` accepted, in milliseconds: five minutes. */
export const maxTimeoutMs = 300_000
/** The most a native engine may write to stderr, in bytes, before the call fails: 64 KiB. */
export const nativeStderrBytes = 64 * bytesPerKibibyte
