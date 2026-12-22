// Brackets in Rust tokens (ci-rust-tokens.ts), for the OS guards of ci-guards.ts: where a bracketed run closes, the open
// brackets as a statement or element reads them, and where an item ends at its `;` or block.
import {tokens, type Place, type Token} from './ci-rust-tokens.ts'

const opens = new Set(['(', '[', '{'])
const closes: Record<string, string> = {')': '(', ']': '[', '}': '{'}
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

/**
 * The open brackets as a statement or element reads them: `<` opens only in a type (`generics`) or a turbofish (`::<`),
 * and `>` closes only an open `<`, never as an arrow (`->`, `=>`) or a comparison. Returns false for a closing bracket
 * with nothing open: the one around the element.
 */
export function bracket(open: string[], text: string, before: readonly string[], generics: boolean): boolean {
  const turbofish = before[0] === ':' && before[1] === ':'
  if (opens.has(text) || (text === '<' && (generics || turbofish))) open.push(text)
  else if (text === '>' && open.at(-1) === '<' && !arrows.has(before[0] ?? '')) open.pop()
  else if (text in closes) {
    if (!open.length) return false
    while (open.length && open.pop() !== closes[text]);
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
    else if (text in closes || (text === '>' && !arrows.has(previous))) depth = Math.max(0, depth - 1)
    previous = text
  }
  return lines.length - 1
}
