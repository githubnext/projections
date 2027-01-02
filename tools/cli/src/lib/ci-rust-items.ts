// Where a Rust item ends, from its tokens (ci-rust-tokens.ts), for ci-rust-extent.ts: its `;`, or its block's closing
// brace, reading a `const` or `static`'s value to its `;`.
import {arrows, closes, closing, opens} from './ci-rust-brackets.ts'
import type {Place, Token} from './ci-rust-tokens.ts'

/**
 * What, right before a `=` with nothing between them, makes it part of an operator (`==`, `!=`, `<=`, `>=`) rather
 * than an item's value's start. A type's closing `>` before ` =` (`Option<u8> = …`) isn't one.
 */
const compared = new Set(['=', '!', '<', '>'])

/**
 * Where an item ends, from its first token: its `;` outside brackets, or its block's closing brace. Past a `=` outside
 * brackets (a `const` or `static`'s value, a `type`'s alias), only its `;` ends it: a block there is part of the value
 * (`if … { … } else { … }`), and `<` and `>` are operators.
 */
export function itemLine(lines: readonly string[], stream: Iterable<Token>): number {
  let depth = 0
  let previous = ''
  // Where the token before ends, so an operator's `=` is told by being right after it.
  let after: Place = {line: -1, column: -1}
  let valued = false
  for (const {text, line, column} of stream) {
    if (depth === 0 && text === '{' && !valued) return closing(lines, {line, column}, '{', '}').line
    if (depth === 0 && text === ';') return line
    const attached = after.line === line && after.column === column
    if (depth === 0 && text === '=' && !(attached && compared.has(previous))) valued = true
    if (opens.has(text) || (text === '<' && !valued)) depth++
    else if (closes.has(text) || (text === '>' && !valued && !arrows.has(previous))) depth = Math.max(0, depth - 1)
    previous = text
    after = {line, column: column + text.length}
  }
  return lines.length - 1
}
