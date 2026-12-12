// What every engine transport shares, on the main thread and in the engine Worker: its limits, its errors, the
// default comparator it runs and the digest that names a module.
import type {Diagnostic} from '@githubnext/projections-schemas'
import {
  artifactByteLimit,
  bigSigma0,
  bigSigma1,
  bitsPerByte,
  blockBytes,
  blockWords,
  bytesPerMebibyte,
  comparatorInputByteLimit,
  digestBytes,
  entityLimit,
  extractionByteLimit,
  extractionDepthLimit,
  hashWords,
  hexRadix,
  initialHash,
  lengthBytes,
  paddingMarker,
  relationshipLimit,
  requestByteLimit,
  responseByteLimit,
  roundConstants,
  rounds,
  scheduleLags,
  smallSigma0,
  smallSigma1,
  wordBits,
  wordBytes,
  wordRange,
} from './constants.js'

/**
 * The engine's enforced ceilings, shared by every transport: counts per extraction, `extractionDepth` in JSON levels
 * (root at depth 0) and the rest in bytes. `extractionBytes` bounds compact extraction JSON, `artifactBytes` a raw
 * saved artifact, `requestBytes`/`responseBytes` one transport envelope each way, and `comparatorInputBytes` the
 * encoded input to the default comparator. Exceeding one fails the call rather than truncating; they are ceilings,
 * not a latency or memory guarantee.
 */
export const limits = Object.freeze({
  entities: entityLimit,
  relationships: relationshipLimit,
  extractionDepth: extractionDepthLimit,
  extractionBytes: extractionByteLimit,
  artifactBytes: artifactByteLimit,
  requestBytes: requestByteLimit,
  responseBytes: responseByteLimit,
  comparatorInputBytes: comparatorInputByteLimit,
})

/** `bytes` in whole mebibytes, for messages: `128 MiB`. */
export function mib(bytes: number): string {
  return `${bytes / bytesPerMebibyte} MiB`
}

/**
 * A semantic failure: the engine rejected the input (invalid extraction, unsupported version, ambiguous identity, a
 * limit) or the default comparator returned an error (code `comparator-error`). The message joins each diagnostic as
 * `code at path: message`, with `/` for the root path.
 */
export class EngineError extends Error {
  /** The engine's error diagnostics, never empty: `severity`, `code`, JSON Pointer `path` and `message`. */
  readonly diagnostics: Diagnostic[]

  constructor(diagnostics: Diagnostic[]) {
    super(diagnostics.map(d => `${d.code} at ${d.path || '/'}: ${d.message}`).join('\n'))
    this.name = 'EngineError'
    this.diagnostics = diagnostics
  }
}

/**
 * A failure to reach the engine or comparator, not a judgement on the input: a spawn, Worker or fetch failure, a
 * timeout, a disposed Worker, an exceeded output limit, a Wasm trap or ABI mismatch, or a malformed response. Its
 * `cause`, when set, is the underlying error. There is no fallback engine, so the operation has not run.
 */
export class EngineTransportError extends Error {
  constructor(message: string, options?: ErrorOptions) {
    super(message, options)
    this.name = 'EngineTransportError'
  }
}

export interface DefaultComparator {
  /** Runs one comparator module call on UTF-8 JSON input bytes. */
  call: (input: Uint8Array) => Promise<Uint8Array>
  /** `sha256:` digest of the comparator module bytes. */
  digest: string
}

/**
 * `sha256:` digest of `bytes`. With Web Crypto where there is `crypto.subtle`, else in JavaScript: a page that isn't a
 * secure context (the agent viewer framed by an app whose own document is plain http or a custom scheme) has none, nor
 * do its Workers.
 */
export async function sha256(bytes: BufferSource): Promise<string> {
  const subtle = (globalThis.crypto as Partial<Crypto> | undefined)?.subtle
  const digest = subtle ? new Uint8Array(await subtle.digest('SHA-256', bytes)) : sha256Bytes(bytesOf(bytes))
  return `sha256:${[...digest].map(byte => byte.toString(hexRadix).padStart(2, '0')).join('')}`
}

function bytesOf(data: BufferSource) {
  return data instanceof ArrayBuffer ? new Uint8Array(data) : new Uint8Array(data.buffer, data.byteOffset, data.byteLength)
}

const rotate = (value: number, bits: number) => (value >>> bits) | (value << (wordBits - bits))
const [s0First, s0Second, s0Shift] = smallSigma0
const [s1First, s1Second, s1Shift] = smallSigma1
const [b0First, b0Second, b0Third] = bigSigma0
const [b1First, b1Second, b1Third] = bigSigma1
/** σ0 and σ1 (FIPS 180-4 §4.1.2), which mix earlier words into each new word of the message schedule. */
const lowerSigma0 = (x: number) => rotate(x, s0First) ^ rotate(x, s0Second) ^ (x >>> s0Shift)
const lowerSigma1 = (x: number) => rotate(x, s1First) ^ rotate(x, s1Second) ^ (x >>> s1Shift)
/** Σ0 and Σ1 (FIPS 180-4 §4.1.2), which mix the working variables `a` and `e` in each round. */
const upperSigma0 = (x: number) => rotate(x, b0First) ^ rotate(x, b0Second) ^ rotate(x, b0Third)
const upperSigma1 = (x: number) => rotate(x, b1First) ^ rotate(x, b1Second) ^ rotate(x, b1Third)

/** The SHA-256 digest of `bytes` (FIPS 180-4), for contexts without Web Crypto. */
export function sha256Bytes(bytes: Uint8Array): Uint8Array {
  // The message, a 1 bit, zeros to 56 bytes modulo 64, then its length in bits as a big-endian 64-bit number.
  const length = Math.ceil((bytes.length + 1 + lengthBytes) / blockBytes) * blockBytes
  const padded = new Uint8Array(length)
  padded.set(bytes)
  padded[bytes.length] = paddingMarker
  const view = new DataView(padded.buffer)
  view.setUint32(length - lengthBytes, Math.floor(bytes.length / (wordRange / bitsPerByte)))
  view.setUint32(length - wordBytes, (bytes.length * bitsPerByte) >>> 0)
  const hash = new Uint32Array(initialHash)
  const w = new Uint32Array(rounds)
  for (let block = 0; block < length; block += blockBytes) {
    for (let t = 0; t < blockWords; t++) w[t] = view.getUint32(block + t * wordBytes)
    for (let t = blockWords; t < rounds; t++) {
      const a = w[t - scheduleLags.sigma0]!
      const b = w[t - scheduleLags.sigma1]!
      w[t] = (w[t - scheduleLags.oldest]! + lowerSigma0(a) + w[t - scheduleLags.plain]! + lowerSigma1(b)) | 0
    }
    const v = Array.from(hash)
    for (let t = 0; t < rounds; t++) {
      const [a, b, c, , e, f, g, h] = v as [number, number, number, number, number, number, number, number]
      const t1 = (h + upperSigma1(e) + ((e & f) ^ (~e & g)) + roundConstants[t]! + w[t]!) | 0
      const t2 = (upperSigma0(a) + ((a & b) ^ (a & c) ^ (b & c))) | 0
      v.pop()
      v.unshift((t1 + t2) | 0)
      v[4] = (v[4]! + t1) | 0
    }
    for (let index = 0; index < hashWords; index++) hash[index] = (hash[index]! + v[index]!) | 0
  }
  const digest = new Uint8Array(digestBytes)
  const out = new DataView(digest.buffer)
  for (let index = 0; index < hashWords; index++) out.setUint32(index * wordBytes, hash[index]!)
  return digest
}
