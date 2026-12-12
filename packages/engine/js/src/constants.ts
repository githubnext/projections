// The engine transports' sizes, limits, timings and the fixed numbers of the formats they speak, named once.

/** Bytes in a kibibyte. */
export const bytesPerKibibyte = 1024
/** Bytes in a mebibyte, the unit the engine's byte limits are written and reported in. */
export const bytesPerMebibyte = 1024 * bytesPerKibibyte

// The engine's ceilings (`limits` in transport.ts). Each mirrors the Rust engine's, so a host rejects what the engine
// would reject before sending it, with the same message.

/** Entities per extraction: the Rust validator's `MAX_ENTITIES`. */
export const entityLimit = 250_000
/** Relationships per extraction: the Rust validator's `MAX_RELATIONSHIPS`. */
export const relationshipLimit = 500_000
/** How deep an extraction's JSON may nest, in levels with the root at 0: the Rust extraction parser's bound. */
export const extractionDepthLimit = 50
/** Compact extraction JSON, in bytes: the Rust validator's `MAX_EXTRACTION_BYTES`. */
export const extractionByteLimit = 128 * bytesPerMebibyte
/**
 * A raw saved artifact, in bytes: the Rust engine's `MAX_JSON_BYTES`, room for a comparison of two extractions at their
 * ceiling and 64 MiB more.
 */
export const artifactByteLimit = 320 * bytesPerMebibyte
/**
 * One request envelope, in bytes: the Rust engine's `MAX_REQUEST_BYTES`, room for a raw artifact at its ceiling escaped
 * as a JSON string (which at most doubles it) and 1 MiB for the request's other fields.
 */
export const requestByteLimit = 641 * bytesPerMebibyte
/** One response envelope, in bytes: the Rust engine's `MAX_RESPONSE_BYTES`, room for a saved document at its ceiling, parsed. */
export const responseByteLimit = 384 * bytesPerMebibyte
/**
 * The encoded input to the default comparator, in bytes: the comparator runtime's `MAX_INPUT_BYTES`, two extractions at
 * their ceiling and 64 MiB more.
 */
export const comparatorInputByteLimit = 320 * bytesPerMebibyte
/**
 * How deep a value sent to the engine may nest, in levels: the Rust JSON parser's bound, deeper than an extraction may
 * nest so that envelopes around one fit.
 */
export const transportDepthLimit = 64

// Native and Worker engines (native.ts, worker.ts)

/** How long one engine call may run before it fails, in milliseconds, when `timeoutMs` isn't given. */
export const defaultTimeoutMs = 30_000
/** The longest `timeoutMs` accepted, in milliseconds: five minutes, past which a call is stuck rather than slow. */
export const maxTimeoutMs = 300_000
/** The most a native engine may write to stderr, in bytes, before the call fails: diagnostics are short. */
export const nativeStderrBytes = 64 * bytesPerKibibyte

// The Wasm modules' ABI (wasm-transport.ts, comparator-transport.ts): a call returns its output's pointer and length
// packed into one 64-bit integer, one in each 32-bit half.

/** Bits in the integer a Wasm call returns its output in. */
export const packedBits = 64
/** How far the high half of a packed result is shifted: the width of a 32-bit Wasm pointer or length. */
export const packedHalfBits = 32n
/** The low half of a packed result. */
export const packedLowMask = 0xffff_ffffn

// SHA-256 (FIPS 180-4), for contexts without Web Crypto (transport.ts)

/** The radix a digest's bytes are written in: hexadecimal. */
export const hexRadix = 16
/** Bits in a byte. */
export const bitsPerByte = 8
/** Bits in a SHA-256 word. */
export const wordBits = 32
/** Bytes in a SHA-256 word. */
export const wordBytes = 4
/** How many values a 32-bit word holds: dividing a number by it gives the word above. */
export const wordRange = 2 ** wordBits
/** Bytes in a SHA-256 message block. */
export const blockBytes = 64
/** Words in a SHA-256 message block. */
export const blockWords = 16
/** Rounds per block, and so words in the message schedule. */
export const rounds = 64
/** Bytes the padding ends with: the message's length in bits, a big-endian 64-bit number. */
export const lengthBytes = 8
/** The byte that starts the padding: a 1 bit, then zeros. */
export const paddingMarker = 0x80
/** Words in the hash value, and so in the digest. */
export const hashWords = 8
/** Bytes in a SHA-256 digest. */
export const digestBytes = 32
/** The initial hash value H(0) (FIPS 180-4 §5.3.3): the first 32 bits of the square roots' fractional parts of the first 8 primes. */
export const initialHash = [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19] as const
/** The round constants K (FIPS 180-4 §4.2.2): the first 32 bits of the cube roots' fractional parts of the first 64 primes. */
export const roundConstants = [
  0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be,
  0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa,
  0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85,
  0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3,
  0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f,
  0x682e6ff3, 0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
] as const
/** σ0's two rotations and its shift (FIPS 180-4 §4.1.2), in the message schedule. */
export const smallSigma0 = [7, 18, 3] as const
/** σ1's two rotations and its shift (FIPS 180-4 §4.1.2), in the message schedule. */
export const smallSigma1 = [17, 19, 10] as const
/** Σ0's three rotations (FIPS 180-4 §4.1.2), in each round. */
export const bigSigma0 = [2, 13, 22] as const
/** Σ1's three rotations (FIPS 180-4 §4.1.2), in each round. */
export const bigSigma1 = [6, 11, 25] as const
/** How far back the message schedule reads for each new word (FIPS 180-4 §6.2.2): W(t-2), W(t-7), W(t-15), W(t-16). */
export const scheduleLags = {sigma1: 2, plain: 7, sigma0: 15, oldest: 16} as const
