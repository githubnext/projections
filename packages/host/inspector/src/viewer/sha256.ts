// SHA-256 and HMAC-SHA256, for the viewer page's proof check (`proof.ts`), in plain code: WebCrypto exists only in
// secure contexts, and a viewer framed by a plain-http page isn't one.
import {
  bitsPerByte,
  blockBytes,
  blockWords,
  highWord,
  hmacInnerPad,
  hmacOuterPad,
  initialHash,
  lengthBytes,
  paddingStart,
  roundConstants,
  roundSigma0,
  roundSigma1,
  scheduleLags,
  scheduleSigma0,
  scheduleSigma1,
  wordBits,
  wordBytes,
} from './constants/sha256.js'

/** The hash's eight working words. */
type HashWords = [number, number, number, number, number, number, number, number]

/** A word rotated right by `by` bits. */
const rotate = (word: number, by: number) => (word >>> by) | (word << (wordBits - by))

/** The three rotations of a word, combined. */
const rotations = (word: number, [a, b, c]: readonly [number, number, number]) => rotate(word, a) ^ rotate(word, b) ^ rotate(word, c)

/** Two rotations and a shift of a word, combined: the message schedule's σ. */
const scheduleSigma = (word: number, [a, b, shift]: readonly [number, number, number]) =>
  rotate(word, a) ^ rotate(word, b) ^ (word >>> shift)

/** The SHA-256 digest of `message`. */
export function sha256(message: Uint8Array): Uint8Array {
  const blocks = Math.ceil((message.length + 1 + lengthBytes) / blockBytes)
  const padded = new Uint8Array(blocks * blockBytes)
  padded.set(message)
  padded[message.length] = paddingStart
  const view = new DataView(padded.buffer)
  const bits = message.length * bitsPerByte
  view.setUint32(padded.length - lengthBytes, Math.floor(bits / highWord))
  view.setUint32(padded.length - wordBytes, bits % highWord)
  const hash: HashWords = [...initialHash]
  const schedule = new Uint32Array(roundConstants.length)
  const word = (index: number) => schedule[index] ?? 0
  for (let block = 0; block < padded.length; block += blockBytes) {
    for (let index = 0; index < blockWords; index++) schedule[index] = view.getUint32(block + index * wordBytes)
    for (let index = blockWords; index < schedule.length; index++) {
      schedule[index] =
        scheduleSigma(word(index - scheduleLags.sigma1), scheduleSigma1) +
        word(index - scheduleLags.plain) +
        scheduleSigma(word(index - scheduleLags.sigma0), scheduleSigma0) +
        word(index - scheduleLags.oldest)
    }
    let [a, b, c, d, e, f, g, h] = hash
    roundConstants.forEach((constant, index) => {
      const choose = (e & f) ^ (~e & g)
      const first = (h + rotations(e, roundSigma1) + choose + constant + word(index)) | 0
      const majority = (a & b) ^ (a & c) ^ (b & c)
      const second = (rotations(a, roundSigma0) + majority) | 0
      ;[h, g, f, e, d, c, b, a] = [g, f, e, (d + first) | 0, c, b, a, (first + second) | 0]
    })
    const worked: HashWords = [a, b, c, d, e, f, g, h]
    worked.forEach((value, index) => {
      hash[index] = ((hash[index] ?? 0) + value) | 0
    })
  }
  const digest = new Uint8Array(hash.length * wordBytes)
  const out = new DataView(digest.buffer)
  hash.forEach((value, index) => out.setUint32(index * wordBytes, value >>> 0))
  return digest
}

/** HMAC-SHA256 (RFC 2104) of `message` keyed by `key`. */
export function hmacSha256(key: Uint8Array, message: Uint8Array): Uint8Array {
  const block = new Uint8Array(blockBytes)
  block.set(key.length > blockBytes ? sha256(key) : key)
  const pad = (byte: number) => block.map(value => value ^ byte)
  const inner = new Uint8Array([...pad(hmacInnerPad), ...message])
  return sha256(new Uint8Array([...pad(hmacOuterPad), ...sha256(inner)]))
}
