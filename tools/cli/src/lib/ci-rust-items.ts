// Where a Rust item ends, from its tokens (ci-rust-tokens.ts), for ci-rust-extent.ts: its `;`, or its block's closing
// brace, reading a `const` or `static`'s value to its `;`, and whether that can be told at all.
import {arrows, closes, opens} from './ci-rust-brackets.ts'
import type {Place, Token} from './ci-rust-tokens.ts'

/**
 * What, right before a `=` with nothing between them, makes it part of an operator (`==`, `!=`, `<=`, `>=`) rather
 * than an item's value's start. A type's closing `>` before ` =` (`Option<u8> = …`) isn't one.
 */
const compared = new Set(['=', '!', '<', '>'])

/**
 * Where an item ends, from its first token: the place of its `;` outside brackets, or of its block's closing brace; or
 * `undefined` when its brackets don't balance before the file ends, so where it ends can't be told. Past a `=` outside
 * brackets (a `const` or `static`'s value, a `type`'s alias), only its `;` ends it: a block there is part of the value
 * (`if … { … } else { … }`), and `<` and `>` are operators. `<` opens a generic's brackets only outside parentheses,
 * square brackets and braces, where a const expression's `<` and `<<` are operators (`[u8; 1 << 3]`, `{ 1 < 2 }`).
 */
export function itemBoundary(stream: Iterable<Token>): Place | undefined {
  const open: string[] = []
  let previous = ''
  // Where the token before ends, so an operator's `=` is told by being right after it.
  let after: Place = {line: -1, column: -1}
  let valued = false
  let body = false
  for (const {text, line, column} of stream) {
    const top = open.length === 0
    const attached = after.line === line && after.column === column
    if (top && text === ';') return {line, column}
    if (top && text === '=' && !(attached && compared.has(previous))) valued = true
    if (opens.has(text)) {
      body ||= top && text === '{' && !valued
      open.push(text)
    } else if (text === '<' && !valued && open.every(bracket => bracket === '<')) open.push(text)
    else if (text === '>' && open.at(-1) === '<' && !arrows.has(previous)) open.pop()
    else if (closes.has(text)) {
      while (open.at(-1) === '<') open.pop()
      if (open.pop() !== closes.get(text)) return undefined
      if (body && open.length === 0) return {line, column}
    }
    previous = text
    after = {line, column: column + text.length}
  }
  return undefined
}

/** The line an item ends on ([`itemBoundary`]), or the file's last when that can't be told: the CI guards read on. */
export function itemLine(lines: readonly string[], stream: Iterable<Token>): number {
  return itemBoundary(stream)?.line ?? lines.length - 1
}
