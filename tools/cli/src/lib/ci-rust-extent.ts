// Where the item, statement or element a `#[cfg(…)]` attribute applies to ends, for the OS guards of ci-guards.ts,
// from the tokens of ci-rust-tokens.ts and without a parser. Measured against tree-sitter over this repository's 418 OS
// cfg attributes (2026-12-21), it ends none early; where they differ, tree-sitter can't see the code (attributes inside
// a macro's tokens, Rust 2024's `unsafe extern`).
import {elementLine} from './ci-rust-elements.ts'
import {itemLine} from './ci-rust-items.ts'
import {afterAttributes, type Place, type Token} from './ci-rust-tokens.ts'
import {attributeLookahead} from '../constants.ts'

/** Keywords that start an item, which ends at its `;` or its block. */
const itemKeywords = new Set([
  'fn',
  'struct',
  'enum',
  'union',
  'impl',
  'mod',
  'trait',
  'const',
  'static',
  'type',
  'use',
  'extern',
  'macro_rules',
  'async',
  'unsafe',
])

/**
 * What an attribute applies to, from its first tokens: an item (ended by its `;` or its block), a `let` statement (ended
 * by its `;`), or an element: an expression statement, match arm, field, variant or argument. A field, variant or
 * parameter (`name: Type`) reads `<…>` as brackets, as an item's signature does; an expression doesn't, where `<`
 * compares.
 */
function kind(first: readonly Token[]): {item: boolean; statement: boolean; generics: boolean} {
  const index = headIndex(first)
  const head = first[index]
  const item = head?.word === true && itemKeywords.has(head.text) && !(head.text === 'unsafe' && first[index + 1]?.text === '{')
  const typed = head?.word === true && first[index + 1]?.text === ':' && first[index + 2]?.text !== ':'
  return {item, statement: head?.text === 'let', generics: typed}
}

/** Where an attribute's target starts, past a visibility: `pub`, `pub(crate)`, `pub(in crate::outer)`. */
function headIndex(first: readonly Token[]): number {
  if (first[0]?.text !== 'pub') return 0
  if (first[1]?.text !== '(') return 1
  const close = first.findIndex(token => token.text === ')')
  if (close < 0) return first.length
  return close + 1
}

/**
 * The line the item, statement or element an attribute applies to ends on, from just after the attribute (ci-guards.ts).
 * An over-run only runs macOS and Windows more than needed, so where it can't tell it reads on.
 */
export function itemEnd(lines: readonly string[], after: Place): number {
  const stream = afterAttributes(lines, after)
  // Read with next(): leaving a for…of would close the stream.
  const first: Token[] = []
  for (let next = stream.next(); !next.done; next = stream.next()) {
    first.push(next.value)
    // Enough to read the head past its visibility, however long `pub(in …)` is.
    if (first.length >= headIndex(first) + attributeLookahead) break
  }
  const all = (function* () {
    yield* first
    yield* stream
  })()
  const found = kind(first)
  return found.item ? itemLine(lines, all) : elementLine(all, after.line, found)
}
