// A JSON value as the GitHub Actions renderer writes it: its text is the value's identity in a matrix's grid.

import {formatValue} from '@githubnext/projections-renderer-kit'

// Inside an object, a key with a space, or a string that could be read as part of the object around it, is quoted, so
// no two values read alike: the text is the value's identity in the grid.
const word = (text: string, spaced: boolean) =>
  text === '' || /[{}"·]/u.test(text) || (!spaced && /\s/u.test(text)) ? JSON.stringify(text) : text

/** A string inside a list: bare when it reads as itself, quoted where it could read as a number, a list or its end. */
const listWord = (text: string) =>
  text === '' || /^(?:true|false|null|-?\d[\d.e+-]*)$/u.test(text) || /[[\]{}",·\s]/u.test(text) ? JSON.stringify(text) : text

/**
 * A JSON value as text: a string as it is, an object (such as a matrix value that pairs versions) as its keys and values
 * in braces (`{os ubuntu · otp 27}`), a list as its items in brackets (`[ubuntu, "24.04"]`), each written the same way
 * however deep, and anything else as the kit writes it (`formatValue`), never as JSON. The text is the value's identity
 * in the grid, so it is never shortened: two values that differ always read differently.
 */
export function asText(value: unknown): string {
  if (typeof value === 'string') return value
  if (typeof value === 'object' && value !== null && !Array.isArray(value)) {
    const pairs = Object.entries(value).map(
      ([key, item]) => `${word(key, false)} ${typeof item === 'string' ? word(item, true) : asText(item)}`,
    )
    return `{${pairs.join(' · ')}}`
  }
  if (Array.isArray(value)) return `[${value.map(item => (typeof item === 'string' ? listWord(item) : asText(item))).join(', ')}]`
  return value === undefined ? '' : formatValue(value)
}
