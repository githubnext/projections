// Strings, template literals and regular expression literals, each read as one token.
import {
  FIRST_SURROGATE,
  HEX_ESCAPE_DIGITS,
  HEX_RADIX,
  LAST_SURROGATE,
  MAX_CODE_POINT,
  UNICODE_ESCAPE_DIGITS,
} from '../constants.ts'

/** A template literal's parts: the text around its substitutions, escapes read, and each substitution as written. */
export interface Template {
  /** The text before, between and after the substitutions: one more than there are substitutions. */
  readonly texts: string[]
  /** Each `${…}` substitution's code, as written. */
  readonly substitutions: string[]
}

/** The error of a source that can't be tokenized, naming its line. */
export class TokenizeError extends Error {}

/** What the literals are read from: the lexer's characters and position, and its substitutions. */
export interface Reader {
  readonly chars: readonly string[]
  at: number
  line: number
  /** How deep the enclosing template substitutions and their brackets nest. */
  readonly outer: number
  /** The parts of the outermost template literal, when `template` reads one. */
  readonly parts: Template | undefined
  /** Where a regular expression's body read from each position, in or out of a class, closes (or that it doesn't). */
  closes: Int32Array | undefined
  /** Reads a template literal's `${…}` substitution, past the `}` that closes it. */
  substitution(): void
}

/** A position whose regular expression body's close isn't known yet. */
const UNKNOWN = -1
/** A position whose regular expression body doesn't close on its line. */
const UNCLOSED = -2

const ASCII_ALPHABETIC = /^[A-Za-z]$/u
const ASCII_HEX = /^[0-9A-Fa-f]$/u
/** What Rust's `u32::from_str_radix(_, 16)` reads: hexadecimal digits, after an optional `+`. */
const HEX_NUMBER = /^\+?[0-9A-Fa-f]+$/u
/** The escapes that stand for one character each. */
const SIMPLE_ESCAPES: ReadonlyMap<string, string> = new Map([
  ['n', '\n'],
  ['t', '\t'],
  ['r', '\r'],
  ['b', '\b'],
  ['f', '\f'],
  ['v', '\v'],
  ['0', '\0'],
])

/** The character the hexadecimal `digits` name, as Rust reads them: none for a surrogate or past the last code point. */
function hexCharacter(digits: string): string | undefined {
  if (!HEX_NUMBER.test(digits)) return undefined
  const code = Number.parseInt(digits.replace(/^\+/u, ''), HEX_RADIX)
  if (code > MAX_CODE_POINT || (code >= FIRST_SURROGATE && code <= LAST_SURROGATE)) return undefined
  else return String.fromCodePoint(code)
}

/** Reads the string the quote `quote` opens, returning its value. */
export function string(reader: Reader, quote: string): string {
  const line = reader.line
  reader.at++
  let value = ''
  for (;;) {
    const c = reader.chars[reader.at]
    if (c === undefined || c === '\n') throw new TokenizeError(`line ${line}: a string never ends`)
    else if (c === quote) {
      reader.at++
      return value
    } else if (c === '\\') value += escape(reader) ?? ''
    else {
      value += c
      reader.at++
    }
  }
}

/** Reads the template literal at the backtick: its value when it has no substitutions. */
export function template(reader: Reader): {value: string | undefined} {
  const line = reader.line
  reader.at++
  let value = ''
  let substitutions = false
  // Only the outermost literal's parts are kept: a nested one is inside a substitution, kept as written.
  const kept = reader.outer === 0 ? reader.parts : undefined
  for (;;) {
    const c = reader.chars[reader.at]
    if (c === undefined) throw new TokenizeError(`line ${line}: a template literal never ends`)
    else if (c === '`') {
      reader.at++
      kept?.texts.push(value)
      return {value: substitutions ? undefined : value}
    } else if (c === '\\') value += escape(reader) ?? ''
    else if (c === '$' && reader.chars[reader.at + 1] === '{') {
      substitutions = true
      reader.at += 2
      const start = reader.at
      reader.substitution()
      if (kept) {
        kept.texts.push(value)
        value = ''
        kept.substitutions.push(reader.chars.slice(start, reader.at - 1).join(''))
      }
    } else {
      if (c === '\n') reader.line++
      value += c
      reader.at++
    }
  }
}

/**
 * Reads the escape sequence at the backslash, returning the character it stands for (none for a line continuation).
 * Only what a path or name could hold matters, so an unknown escape stands for its character.
 */
function escape(reader: Reader): string | undefined {
  reader.at++
  const c = reader.chars[reader.at]
  if (c === undefined) return undefined
  reader.at++
  const simple = SIMPLE_ESCAPES.get(c)
  if (simple !== undefined) return simple
  else if (c === 'x') return hex(reader, HEX_ESCAPE_DIGITS)
  else if (c === 'u' && reader.chars[reader.at] === '{') return braced(reader)
  else if (c === 'u') return hex(reader, UNICODE_ESCAPE_DIGITS)
  else if (c === '\r') {
    if (reader.chars[reader.at] === '\n') reader.at++
    reader.line++
    return undefined
  } else if (c === '\n' || c === '\u2028' || c === '\u2029') {
    reader.line++
    return undefined
  } else return c
}

/** Reads a `\u{…}` escape's braces and digits, after its `u`. */
function braced(reader: Reader): string | undefined {
  reader.at++
  let digits = ''
  for (let c = reader.chars[reader.at]; c !== undefined && ASCII_HEX.test(c); c = reader.chars[reader.at]) {
    digits += c
    reader.at++
  }
  if (reader.chars[reader.at] === '}') reader.at++
  return hexCharacter(digits)
}

/** Reads `digits` hexadecimal digits, when they name a character. */
function hex(reader: Reader, digits: number): string | undefined {
  if (reader.at + digits > reader.chars.length) return undefined
  const found = hexCharacter(reader.chars.slice(reader.at, reader.at + digits).join(''))
  if (found !== undefined) reader.at += digits
  return found
}

/**
 * Reads the regular expression literal at the `/`, with its flags; false, reading nothing, when no `/` closes it on its
 * line, so the `/` is a division after all.
 */
export function regex(reader: Reader): boolean {
  const close = regexClose(reader, reader.at + 1)
  if (close === undefined) return false
  let at = close + 1
  while (at < reader.chars.length && ASCII_ALPHABETIC.test(reader.chars[at]!)) at++
  reader.at = at
  return true
}

/**
 * Where the `/` that closes a regular expression's body starting at `from` is, outside `[…]` classes and escapes, on the
 * same line. Each position's answer, in or out of a class, is kept once found (it depends only on the text after it),
 * so a failed read from one `/` never stops a later `/` on the line from starting one, and each position is walked at
 * most twice in all.
 */
function regexClose(reader: Reader, from: number): number | undefined {
  const {chars} = reader
  reader.closes ??= new Int32Array(2 * (chars.length + 1)).fill(UNKNOWN)
  const closes = reader.closes
  const walked: number[] = []
  let at = from
  let inClass = false
  let found = UNCLOSED
  for (;;) {
    const slot = 2 * Math.min(at, chars.length) + (inClass ? 1 : 0)
    if (closes[slot] !== UNKNOWN) {
      found = closes[slot]!
      break
    }
    walked.push(slot)
    const c = chars[at]
    const next = chars[at + 1]
    if (c === undefined || c === '\n' || (c === '\\' && (next === undefined || next === '\n'))) break
    else if (c === '\\') at++
    else if (c === '[') inClass = true
    else if (c === ']') inClass = false
    else if (c === '/' && !inClass) {
      found = at
      break
    }
    at++
  }
  for (const slot of walked) closes[slot] = found
  return found === UNCLOSED ? undefined : found
}
