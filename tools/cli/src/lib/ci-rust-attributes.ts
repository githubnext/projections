// The `cfg` attributes of Rust source, from the tokens of ci-rust-tokens.ts, for ci-guards.ts and
// tools/scripts/check-processes.mjs: read as code, so never one in a comment or a string.
import {tokens, type Place} from './ci-rust-tokens.ts'

/** A `cfg` attribute that starts its line: where its condition's `(` is, and whether it's an inner one (`#![cfg(…)]`). */
export interface CfgAttribute {
  /** The line of its `#`. */
  line: number
  open: Place
  inner: boolean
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
  for (const [index, token] of all.entries()) {
    if (token.text !== '#' || lines[token.line]?.search(/\S/u) !== token.column) continue
    const follows = (expected: readonly string[]) => expected.every((text, offset) => all[index + 1 + offset]?.text === text)
    const inner = follows(innerCfg)
    if (!inner && !follows(outerCfg)) continue
    const open = all[index + (inner ? innerCfg.length : outerCfg.length)]
    if (open) found.push({line: token.line, open: {line: open.line, column: open.column}, inner})
  }
  return found
}
