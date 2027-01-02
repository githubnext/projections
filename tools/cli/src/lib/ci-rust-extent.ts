// Where the item, statement or element a `#[cfg(…)]` attribute applies to ends, for the OS guards of ci-guards.ts,
// from the tokens of ci-rust-tokens.ts and without a parser. Measured against tree-sitter over this repository's 418 OS
// cfg attributes (2026-12-21), it ends none early; where they differ, tree-sitter can't see the code (attributes inside
// a macro's tokens, Rust 2024's `unsafe extern`).
import {bracket} from './ci-rust-brackets.ts'
import {itemBoundary, itemLine} from './ci-rust-items.ts'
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

/** What ends an element outside brackets; a `let` statement, whose patterns hold no bare comma, ends at its `;` alone. */
const ends = {element: new Set([';', ',']), statement: new Set([';'])}
/** What, after a block, carries an expression on: `else`, a method call, `?`, an operator, another block, an index. */
const continues = new Set(['else', 'as', '.', '?', '=', '!', '<', '>', '&', '|', '+', '-', '*', '/', '%', '^', '{', '[', '('])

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
 * Where a statement or element ends, from its first token: its `;`, an element's `,`, the bracket that closes around
 * it, or (an element) a block that nothing carries on (`else`, `.method()`, `?`, an operator, another block).
 */
function elementLine(stream: Iterable<Token>, from: number, {statement, generics}: {statement: boolean; generics: boolean}): number {
  const end = statement ? ends.statement : ends.element
  const open: string[] = []
  const before = ['', '']
  let last = from
  let block: number | undefined
  for (const token of stream) {
    const {text, line} = token
    if (block !== undefined) {
      if (ends.element.has(text)) return line
      if (!continues.has(text)) return block
      block = undefined
    }
    if (!bracket(open, text, before, generics)) return last
    if (!open.length && text === '}' && !statement) block = line
    else if (!open.length && end.has(text)) return line
    before.unshift(text)
    before.length = 2
    last = token.end
  }
  return block ?? last
}

/** What an attribute applies to, read from just after it: its first tokens, all of them from there, and its kind. */
function target(lines: readonly string[], after: Place) {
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
  return {all, found: kind(first)}
}

/**
 * The line the item, statement or element an attribute applies to ends on, from just after the attribute (ci-guards.ts).
 * An over-run only runs macOS and Windows more than needed, so where it can't tell it reads on.
 */
export function itemEnd(lines: readonly string[], after: Place): number {
  const {all, found} = target(lines, after)
  return found.item ? itemLine(lines, all) : elementLine(all, after.line, found)
}

/**
 * Where the item an attribute applies to ends, from just after the attribute: the place of its `;` or its block's `}`.
 * `undefined` when that can't be told ([`itemBoundary`]), or when the attribute applies to a statement, match arm, field
 * or other element, where an expression's end can't always be told without a parser (tools/scripts/check-processes.mjs,
 * which never leaves those out).
 */
export function itemOnlyEnd(lines: readonly string[], after: Place): Place | undefined {
  const {all, found} = target(lines, after)
  return found.item ? itemBoundary(all) : undefined
}
