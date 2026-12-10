// The extractor helpers' numbers, each named once.

/** The most warnings one extraction reports; the rest are dropped. The Python module, Rust SDK and Go SDK keep as many. */
export const MAX_WARNINGS = 20
/** Token estimates' costs are thousandths of a token, and their ranges per mille of the estimate. */
export const MILLI_PER_TOKEN = 1000
/** The radix of the code points in a token weight table's `classes` ranges. */
export const HEX_RADIX = 16
/** The first code point past ASCII. */
export const FIRST_NON_ASCII = 0x80
