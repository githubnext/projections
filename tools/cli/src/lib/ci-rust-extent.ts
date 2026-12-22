// Where the item, statement or element a `#[cfg(…)]` attribute applies to ends, for the OS guards of ci-guards.ts,
// from the tokens of ci-rust-tokens.ts and without a parser. Measured against tree-sitter over this repository's 418 OS
// cfg attributes (2026-12-21), it ends none early; where they differ, tree-sitter can't see the code (attributes inside
// a macro's tokens, Rust 2024's `unsafe extern`).
import {closing} from './ci-rust.ts'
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
/** Brackets: with generics (a signature, a field's type), `<…>` too, where an expression's `<` compares. */
const opens = {plain: new Set(['(', '[', '{']), generics: new Set(['(', '[', '{', '<'])}
const closes = {plain: new Set([')', ']', '}']), generics: new Set([')', ']', '}', '>'])}
/** What ends an element outside brackets; a `let` statement, whose patterns hold no bare comma, ends at its `;` alone. */
const ends = {element: new Set([';', ',']), statement: new Set([';'])}
/** What, after a block, carries an expression on: `else`, a method call, `?`, an operator. */
const continues = new Set(['else', 'as', '.', '?', '=', '!', '<', '>', '&', '|', '+', '-', '*', '/', '%', '^'])
/** What makes a following `>` an arrow (`->`, `=>`), not a closing bracket. */
const arrows = new Set(['-', '='])

/**
 * What an attribute applies to, from its first tokens: an item (ended by its `;` or its block), a `let` statement (ended
 * by its `;`), or an element: an expression statement, match arm, field, variant or argument. A field, variant or
 * parameter (`name: Type`) reads `<…>` as brackets, as an item's signature does; an expression doesn't, where `<`
 * compares.
 */
function kind(first: readonly Token[]): {item: boolean; statement: boolean; generics: boolean} {
  let index = first[0]?.text === 'pub' ? 1 : 0
  if (index === 1 && first[1]?.text === '(') index = first.findIndex((token, at) => at > 1 && token.text === ')') + 1
  const head = first[index]
  const item = head?.word === true && itemKeywords.has(head.text) && !(head.text === 'unsafe' && first[index + 1]?.text === '{')
  const typed = head?.word === true && first[index + 1]?.text === ':' && first[index + 2]?.text !== ':'
  return {item, statement: head?.text === 'let', generics: typed}
}

/** Where an item ends, from its first token: its `;` outside brackets, or its block's closing brace. */
function itemLine(lines: readonly string[], stream: Iterable<Token>): number {
  let depth = 0
  let previous = ''
  for (const {text, line, column} of stream) {
    if (depth === 0 && text === '{') return closing(lines, {line, column}, '{', '}').line
    if (depth === 0 && text === ';') return line
    if (opens.generics.has(text)) depth++
    else if (closes.generics.has(text) && !(text === '>' && arrows.has(previous))) depth = Math.max(0, depth - 1)
    previous = text
  }
  return lines.length - 1
}

/**
 * Where a statement or element ends, from its first token: its `;`, an element's `,`, the bracket that closes around
 * it, or a block that nothing carries on (`else`, `.method()`, `?`, an operator).
 */
function elementLine(stream: Iterable<Token>, from: number, {statement, generics}: {statement: boolean; generics: boolean}): number {
  const [open, close] = generics ? [opens.generics, closes.generics] : [opens.plain, closes.plain]
  const end = statement ? ends.statement : ends.element
  let depth = 0
  let last = from
  let block: number | undefined
  for (const {text, line} of stream) {
    if (block !== undefined) {
      if (ends.element.has(text)) return line
      if (!continues.has(text)) return block
      block = undefined
    }
    if (open.has(text)) depth++
    else if (close.has(text) && depth === 0) return last
    else if (close.has(text)) {
      depth--
      if (depth === 0 && text === '}') block = line
    } else if (depth === 0 && end.has(text)) return line
    last = line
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
    if (first.length === attributeLookahead) break
  }
  const all = (function* () {
    yield* first
    yield* stream
  })()
  const found = kind(first)
  return found.item ? itemLine(lines, all) : elementLine(all, after.line, found)
}
