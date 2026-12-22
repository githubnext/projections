// Reading Rust source without a parser, for the OS guards of ci-guards.ts: where a bracketed run closes, where the item
// an attribute applies to ends, and which files the out-of-line modules a file declares live in. It skips string
// literals and line comments; it's for finding the extent of `#[cfg(…)]` items, not for anything a compiler must agree
// with.
import type {Range} from './ci-lines.ts'

/** A place in a file's lines: line and column, both from 0. */
interface Place {
  line: number
  column: number
}

/** The characters of a file from a place on, outside string literals and line comments, with their places. */
function* code(lines: readonly string[], {line, column}: Place): Generator<Place & {char: string; before: string}> {
  for (let index = line; index < lines.length; index++) {
    const text = lines[index] ?? ''
    let quoted = false
    for (let at = index === line ? column : 0; at < text.length; at++) {
      const char = text[at] ?? ''
      if (quoted && char === '\\') at++
      else if (char === '"') quoted = !quoted
      else if (!quoted && char === '/' && text[at + 1] === '/') break
      else if (!quoted) yield {char, before: text[at - 1] ?? '', line: index, column: at}
    }
  }
}

/** Where a balanced run of brackets that opens at `from` closes. */
export function closing(lines: readonly string[], from: Place, open: string, close: string): Place {
  let depth = 0
  for (const {char, line, column} of code(lines, from)) {
    if (char === open) depth++
    else if (char === close && --depth === 0) return {line, column}
  }
  return {line: lines.length - 1, column: 0}
}

/**
 * The line the item an attribute applies to ends on, from just after the attribute: its block's closing line, or the
 * `;` that ends it outside any bracket (a signature's `[bool; 7]` doesn't).
 */
export function itemEnd(lines: readonly string[], after: Place): number {
  let depth = 0
  for (const {char, before, line, column} of code(lines, after)) {
    if ('([<'.includes(char)) depth++
    else if (')]'.includes(char) || (char === '>' && before !== '-')) depth = Math.max(0, depth - 1)
    else if (depth === 0 && char === ';') return line
    else if (depth === 0 && char === '{') return closing(lines, {line, column}, '{', '}').line
  }
  return lines.length - 1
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
