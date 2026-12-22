// Reading Rust source without a parser, for the OS guards of ci-guards.ts: where a bracketed run closes, and which files
// the out-of-line modules a file declares live in. Where the item an attribute applies to ends is ci-rust-extent.ts's.
import type {Range} from './ci-lines.ts'
import {tokens, type Place} from './ci-rust-tokens.ts'

/** Where a balanced run of brackets that opens at `from` closes. */
export function closing(lines: readonly string[], from: Place, open: string, close: string): Place {
  let depth = 0
  for (const {text, line, column} of tokens(lines, from)) {
    if (text === open) depth++
    else if (text === close && --depth === 0) return {line, column}
  }
  return {line: lines.length - 1, column: 0}
}

/** An out-of-line module declaration: `mod unix;`, `pub(crate) mod windows;`. */
const moduleDeclaration = /^\s*(?:pub(?:\([^)]*\))?\s+)?mod\s+(\w+)\s*;/u

/** A crate root, whose modules live beside it: lib.rs, main.rs, build.rs, a test, example, bench or binary. */
const crateRoot = /(?:^|\/)(?:lib|main|build)\.rs$|(?:^|\/)(?:tests|examples|benches|src\/bin)\/[^/]+\.rs$/u

/**
 * The files, as globs, of the out-of-line modules declared in `ranges` of a Rust file: each module's file and its own
 * submodules. A module with a `#[path]` is a file other crates name too, so it isn't followed.
 */
export function moduleFiles(path: string, lines: readonly string[], ranges: readonly Range[]): string[] {
  const name = path.slice(path.lastIndexOf('/') + 1)
  const parent = path.slice(0, path.lastIndexOf('/'))
  const directory = name === 'mod.rs' || crateRoot.test(path) ? parent : `${parent}/${name.replace(/\.rs$/u, '')}`
  return ranges.flatMap(({from, to}) => {
    const item = lines.slice(from - 1, to)
    if (item.some(line => /^\s*#\[path\b/u.test(line))) return []
    return item.flatMap(line => {
      const module = moduleDeclaration.exec(line)?.[1]
      return module === undefined ? [] : [`${directory}/${module}.rs`, `${directory}/${module}/**`]
    })
  })
}
