// The token estimator's weight tables, character classes and the decisions its pre-tokenizer makes from them, a port
// of packages/tokens/src/classes.rs, pieces.rs and weights.rs.
import {FIRST_NON_ASCII} from './constants.ts'

/** What a piece of one table costs: its lengths' costs in thousandths of a token, and each character past them. */
export interface Costs {
  lengths: number[]
  beyond: number
}

/** A measured range, per mille of the estimate. */
export interface Range {
  low: number
  high: number
}

/** A version's weight table, `packages/tokens/weights/<version>.json`. */
export interface WeightTable {
  estimator: string
  pretokenizer: number
  default: string
  scripts: string[]
  classes: [string, string, string][]
  common: string
  families: Record<string, {description: string; range?: Range; spans?: string[]; tables: Record<string, Costs>}>
}

/** A character's class: a fixed one, or the index of a letter's script in the table's `scripts`. */
export type CharClass = 'upper' | 'lower' | 'digit' | 'space' | 'blank' | 'newline' | 'punct' | 'cjk' | 'emoji' | number

/** The classes a table's `classes` ranges name, besides its scripts. */
export const NAMED_CLASSES: Readonly<Record<string, CharClass>> = {
  digit: 'digit',
  blank: 'blank',
  newline: 'newline',
  punct: 'punct',
  cjk: 'cjk',
  emoji: 'emoji',
}

/** The tables every version has, in order; each script's table follows them, in the order of `scripts`. */
export const FIXED_TABLES = [
  'spaces',
  'newlines',
  'lower',
  'capitalized',
  'upper',
  'common',
  'prefix',
  'digits',
  'punct',
  'breaks',
  'cjk',
  'emoji',
]
export const tableIndex = (name: string) => FIXED_TABLES.indexOf(name)

/** An item that must be there: the estimator's own tables and indexes always are, so a missing one is a bug. */
export function at<T>(items: readonly T[], index: number): T {
  const item = items[index]
  if (item === undefined) throw new RangeError(`no item ${index} of ${items.length}`)
  return item
}

/** What the pre-tokenizer reads from a version's table. */
export interface Lexicon {
  other: number
  ranges: [number, number, CharClass][]
  common: ReadonlySet<string>
}

/** The class of an ASCII character. */
function asciiClass(c: string): CharClass {
  if (c >= 'A' && c <= 'Z') return 'upper'
  if (c >= 'a' && c <= 'z') return 'lower'
  if (c >= '0' && c <= '9') return 'digit'
  if (c === ' ') return 'space'
  if (c === '\n' || c === '\r') return 'newline'
  if (c === '\t' || c === '\v' || c === '\f') return 'blank'
  return 'punct'
}

/** A character's class: ASCII by its rules, anything else by the range holding it, else the `other` script. */
export function classify(c: string, table: Lexicon): CharClass {
  const code = c.codePointAt(0) ?? 0
  if (code < FIRST_NON_ASCII) return asciiClass(c)
  let low = 0
  let high = table.ranges.length
  while (low < high) {
    const middle = Math.floor((low + high) / 2)
    if (at(table.ranges, middle)[1] < code) low = middle + 1
    else high = middle
  }
  const range = table.ranges[low]
  return range && range[0] <= code ? range[2] : table.other
}

export const isLetter = (c: CharClass | undefined) => c === 'upper' || c === 'lower' || typeof c === 'number'
export const isWhitespace = (c: CharClass | undefined) => c === 'space' || c === 'blank' || c === 'newline'

/** A cost term: a table, by its index, read at a length. */
export type Term = [table: number, length: number]

/** Whether a blank joins the piece after it, as o200k's pattern joins it: a space joins a word, punctuation, CJK or
 * emoji (digits take none), and any other blank, such as a tab, joins a word as its prefix. */
export function joins(blank: CharClass, next: CharClass): boolean {
  if (blank === 'space') return isLetter(next) || next === 'punct' || next === 'cjk' || next === 'emoji'
  return blank === 'blank' && isLetter(next)
}

/** The table a run of one class reads. */
export function runTable(c: CharClass): number {
  if (c === 'digit') return tableIndex('digits')
  if (c === 'cjk') return tableIndex('cjk')
  if (c === 'emoji') return tableIndex('emoji')
  return tableIndex('punct')
}

/** A word's ASCII letters by its shape: lowercase, uppercase, capitalized, or an uppercase run before a capitalized
 * word (`HTTPServer` costs as `HTTP` and `Server`). */
export function wordTerms(uppers: number, lowers: number): Term[] {
  if (uppers === 0) return [[tableIndex('lower'), lowers]]
  if (lowers === 0) return [[tableIndex('upper'), uppers]]
  if (uppers === 1) return [[tableIndex('capitalized'), 1 + lowers]]
  return [
    [tableIndex('upper'), uppers - 1],
    [tableIndex('capitalized'), 1 + lowers],
  ]
}
