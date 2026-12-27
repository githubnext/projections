// Brackets in Rust tokens (ci-rust-tokens.ts), for the OS guards of ci-guards.ts: where a bracketed run closes, the open
// brackets as a statement or element reads them, and where an item ends at its `;` or block.
import {tokens, type Place, type Token} from './ci-rust-tokens.ts'

const opens = new Set(['(', '[', '{'])
/** Each closing bracket's opening one: a Map, so no inherited key (`constructor`) reads as a bracket. */
const closes = new Map([
  [')', '('],
  [']', '['],
  ['}', '{'],
])
/** A type's name, whose `<` opens its arguments: `Result<`, `Vec<`. A comparison with one only reads on. */
const typeName = /^[A-Z]/u
/** What makes a following `>` an arrow (`->`, `=>`), not a closing bracket. */
const arrows = new Set(['-', '='])

/** Where a balanced run of brackets that opens at `from` closes. */
export function closing(lines: readonly string[], from: Place, open: string, close: string): Place {
  let depth = 0
  for (const {text, line, column} of tokens(lines, from)) {
    if (text === open) depth++
    else if (text === close && --depth === 0) return {line, column}
  }
  return {line: lines.length - 1, column: 0}
}

/** Whether a `<` opens type arguments: in a type (`generics`), a turbofish (`::<`), another's arguments, or after a type's name. */
function opensArguments(open: readonly string[], before: readonly string[], generics: boolean): boolean {
  const turbofish = before[0] === ':' && before[1] === ':'
  return generics || turbofish || open.at(-1) === '<' || typeName.test(before[0] ?? '')
}

/**
 * The open brackets as a statement or element reads them: `<` opens only type arguments (`opensArguments`), and `>`
 * closes only an open `<`, never as an arrow (`->`, `=>`) or a comparison. Returns false for a closing bracket with
 * nothing open: the one around the element.
 */
export function bracket(open: string[], text: string, before: readonly string[], generics: boolean): boolean {
  const matching = closes.get(text)
  if (opens.has(text) || (text === '<' && opensArguments(open, before, generics))) open.push(text)
  else if (text === '>' && open.at(-1) === '<' && !arrows.has(before[0] ?? '')) open.pop()
  else if (matching !== undefined) {
    if (!open.length) return false
    while (open.length && open.pop() !== matching);
  }
  return true
}

/** Where an item ends, from its first token: its `;` outside brackets, or its block's closing brace. */
export function itemLine(lines: readonly string[], stream: Iterable<Token>): number {
  let depth = 0
  let previous = ''
  for (const {text, line, column} of stream) {
    if (depth === 0 && text === '{') return closing(lines, {line, column}, '{', '}').line
    if (depth === 0 && text === ';') return line
    if (opens.has(text) || text === '<') depth++
    else if (closes.has(text) || (text === '>' && !arrows.has(previous))) depth = Math.max(0, depth - 1)
    previous = text
  }
  return lines.length - 1
}
