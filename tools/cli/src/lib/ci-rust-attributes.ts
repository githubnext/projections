// The `cfg` attributes of Rust source, from the tokens of ci-rust-tokens.ts, for ci-guards.ts and
// tools/scripts/check-processes.mjs: read as code, so never one in a comment or a string.
import {closing} from './ci-rust-brackets.ts'
import {tokens, type Place} from './ci-rust-tokens.ts'

/** A `cfg` attribute that starts its line: where its condition's `(` is, and whether it's an inner one (`#![cfg(…)]`). */
export interface CfgAttribute {
  /** The line of its `#`. */
  line: number
  open: Place
  inner: boolean
  /**
   * For an inner attribute, the item it applies to, from its start (its attributes and signature) to its block's `}`:
   * the lines (from 0) and the places of its first token and that brace. An inline module or a function. `undefined` for one at the file's level, which
   * applies to the whole file, and for an outer one.
   */
  scope?: {from: number; to: number; start: Place; end: Place}
}

/** The tokens that start an outer (`#[cfg(`) or inner (`#![cfg(`) `cfg` attribute, after its `#`. */
const outerCfg = ['[', 'cfg', '(']
const innerCfg = ['!', '[', 'cfg', '(']

/**
 * The `cfg` attributes of a file that start their lines, read from its tokens: never one in a comment, a doc comment or
 * a string, whatever the line looks like.
 */
export function cfgAttributes(lines: readonly string[]): CfgAttribute[] {
  const all = [...tokens(lines, {line: 0, column: 0})]
  const found: CfgAttribute[] = []
  // The braces open at each token, each with the line its item starts on (the first token after the `{`, `}` or `;`
  // before it, a `;` in a signature's brackets, `[u8; 7]`, aside): the innermost is the block an inner attribute there
  // applies to.
  // Each brace starts its own count of the parentheses and square brackets open inside it, and keeps the count around it.
  const braces: {brace: Place; start: Place; bracketed: number}[] = []
  let start: Place | undefined
  let bracketed = 0
  for (const [index, token] of all.entries()) {
    start ??= {line: token.line, column: token.column}
    const boundary = bracketed === 0
    if (token.text === '(' || token.text === '[') bracketed++
    else if ((token.text === ')' || token.text === ']') && bracketed > 0) bracketed--
    else if (token.text === '{') {
      braces.push({brace: token, start, bracketed})
      bracketed = 0
    } else if (token.text === '}') bracketed = braces.pop()?.bracketed ?? 0
    // A `{`, `}` or `;` in a signature's brackets (`[u8; { 7 }]`) is part of the item, not the end of one.
    if (['{', '}', ';'].includes(token.text) && boundary && bracketed === 0) start = undefined
    if (token.text !== '#' || lines[token.line]?.search(/\S/u) !== token.column) continue
    const follows = (expected: readonly string[]) => expected.every((text, offset) => all[index + 1 + offset]?.text === text)
    const inner = follows(innerCfg)
    if (!inner && !follows(outerCfg)) continue
    const open = all[index + (inner ? innerCfg.length : outerCfg.length)]
    if (!open) continue
    const block = inner ? braces.at(-1) : undefined
    const end = block && closing(lines, block.brace, '{', '}')
    const scope = block && end && {from: block.start.line, to: end.line, start: block.start, end}
    found.push({line: token.line, open: {line: open.line, column: open.column}, inner, ...(scope && {scope})})
  }
  return found
}
