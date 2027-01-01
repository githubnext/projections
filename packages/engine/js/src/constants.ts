// The engine package's sizes, limits and timings, named once.

import {bytesPerKibibyte, bytesPerMebibyte} from './constants/worker.js'

export {bytesPerKibibyte, bytesPerMebibyte} from './constants/worker.js'

// Limits read outside the Worker. The Worker's modules (worker-entry.js, wasm-transport.js, comparator-transport.js and
// transport.js) import only each other and constants/worker.js, because hosts serve exactly those files to it, so the
// numbers they read are named there.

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

/** The most starts `launch` keeps in its record: the oldest go first, so a long-lived process's record stays bounded. */
export const maxStarted = 500
