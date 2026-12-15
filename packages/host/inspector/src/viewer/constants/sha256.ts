// SHA-256's constants (FIPS 180-4), which the viewer page's proof check (`viewer/sha256.ts`) hashes with: it runs in
// pages where WebCrypto isn't available (a viewer framed by a plain-http page isn't a secure context).

/** The first 32 bits of the fractional parts of the cube roots of the first 64 primes: one per round. */
export const roundConstants = [
  0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be,
  0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa,
  0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85,
  0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3,
  0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f,
  0x682e6ff3, 0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
] as const

/** The first 32 bits of the fractional parts of the square roots of the first 8 primes: the hash before any block. */
export const initialHash = [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19] as const

/** A block's bytes, a word's bytes and bits, and a block's words. */
export const blockBytes = 64
export const wordBytes = 4
export const wordBits = 32
export const blockWords = 16
/** The byte that starts the padding, and the bytes the message's length in bits takes at the end of the last block. */
export const paddingStart = 0x80
export const lengthBytes = 8
export const bitsPerByte = 8
/** The value of the high word of a 64-bit length: 2^32. */
export const highWord = 2 ** wordBits

/** The rotations (and, last, the shift) of the message schedule's σ0 and σ1, and the rounds' Σ0 and Σ1. */
export const scheduleSigma0 = [7, 18, 3] as const
export const scheduleSigma1 = [17, 19, 10] as const
export const roundSigma0 = [2, 13, 22] as const
export const roundSigma1 = [6, 11, 25] as const
/** How far back the message schedule reads its earlier words: for σ0, for σ1, plain, and the oldest. */
export const scheduleLags = {sigma0: 15, sigma1: 2, plain: 7, oldest: 16} as const

/** HMAC (RFC 2104): the inner and outer pads' bytes. */
export const hmacInnerPad = 0x36
export const hmacOuterPad = 0x5c
