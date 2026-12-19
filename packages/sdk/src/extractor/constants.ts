// The extractor helpers' numbers, each named once.

export {MAX_WARNINGS} from './constants/contract.generated.ts'
/** Token estimates' costs are thousandths of a token, and their ranges per mille of the estimate. */
export const MILLI_PER_TOKEN = 1000
/** The radix of the code points in a token weight table's `classes` ranges. */
export const HEX_RADIX = 16
/** The values a byte takes, which a scope glob's class picks among. */
export const BYTE_VALUES = 256
/** The first code point past ASCII. */
export const FIRST_NON_ASCII = 0x80
/** Maximum extraction JSON depth, counted from the document root as depth zero. */
export const MAX_EXTRACTION_DEPTH = 50
