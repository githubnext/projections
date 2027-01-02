// Where the item, statement or element a `#[cfg(…)]` attribute applies to ends, for the OS guards of ci-guards.ts,
// from the tokens of ci-rust-tokens.ts and without a parser. Measured against tree-sitter over this repository's 418 OS
// cfg attributes (2026-12-21), it ends none early; where they differ, tree-sitter can't see the code (attributes inside
// a macro's tokens, Rust 2024's `unsafe extern`).
import {bracket} from './ci-rust-brackets.ts'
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

/** What, after a match arm's block body, carries it on besides a method call or field (`.`): `?` and a cast. */
const postfixes = new Set(['?', 'as'])

/** What may come before a match arm's block body: `unsafe { … }`, `async { … }`, `async move { … }`. */
const blockPrefixes = new Set(['unsafe', 'async', 'move'])

/** What ends an element outside brackets; a `let` statement, whose patterns hold no bare comma, ends at its `;` alone. */
const ends = {element: new Set([';', ',']), statement: new Set([';'])}
/**
 * What, after a block, carries an expression on: `else`, a cast, `?`, the operators no pattern or statement starts
 * with, and another block (`if unsafe { … } { … }`), which no match arm starts with. `(`, `[`, `-` and `*` can start the
 * next match arm or statement, so they don't.
 */
const continues = new Set(['else', 'as', '?', '=', '<', '>', '+', '/', '%', '^', '{'])
/**
 * What, after a block, carries an expression on only with the token that follows: `&&`, `||` and `!=`, but not a
 * reference or `|` pattern or a `!`; and a method call or field (`.`), but not a range pattern (`..`).
 */
const carriesWith: ReadonlyMap<string, (next: string) => boolean> = new Map([
  ['&', (next: string) => next === '&'],
  ['|', (next: string) => next === '|'],
  ['!', (next: string) => next === '='],
  ['.', (next: string) => next !== '.'],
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
 * Where a statement or element ends, from its first token: its `;`, an element's `,`, the bracket that closes around
 * it, or (an element) a block that nothing carries on (`else`, `.method()`, `?`, an operator, another block).
 */
function elementLine(stream: Iterable<Token>, from: number, {statement, generics}: {statement: boolean; generics: boolean}): number {
  const end = statement ? ends.statement : ends.element
  const open: string[] = []
  const before = ['', '']
  let last = from
  let block: number | undefined
  // A token after a block that carries the expression on only with the one that follows it.
  let pending: string | undefined
  // A match arm's body (`pattern => …`) once its `=>` is read: `expected` until its first token says whether it's a block
  // (`{ … }`, `unsafe { … }`), which ends the arm unless a postfix carries it on, or an expression (`if … { … } else
  // { … }`), which reads on as any other.
  let arm: 'none' | 'expected' | 'block' | 'expression' = 'none'
  // Whether the block just ended is an arm's body, which only a postfix (`.method()`, `?`, `as`) carries on.
  let postfix = false
  // In a match arm, the last block it was read on past: a second `=>` says that was the next arm's pattern
  // (`&&None =>`), so the arm ended there.
  let resumed: number | undefined
  for (const token of stream) {
    const {text, line} = token
    if (pending !== undefined) {
      if (!carriesWith.get(pending)?.(text)) return block ?? last
      before.unshift(pending)
      pending = undefined
      resumed = block
      block = undefined
    } else if (block !== undefined) {
      if (ends.element.has(text)) return line
      if (carriesWith.has(text) && (!postfix || text === '.')) {
        pending = text
        postfix = false
        continue
      }
      if (!(postfix ? postfixes : continues).has(text)) return block
      resumed = block
      block = undefined
      postfix = false
    }
    if (!bracket(open, text, before, generics)) return last
    if (arm === 'expected' && !blockPrefixes.has(text)) arm = text === '{' ? 'block' : 'expression'
    if (!open.length && text === '>' && before[0] === '=') {
      if (arm !== 'none' && resumed !== undefined) return resumed
      arm = 'expected'
    }
    if (!open.length && text === '}' && !statement) {
      block = line
      postfix = arm === 'block'
      if (postfix) arm = 'expression'
    } else if (!open.length && end.has(text)) return line
    before.unshift(text)
    before.length = 2
    last = token.end
  }
  return block ?? last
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
