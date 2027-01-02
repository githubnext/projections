// Reading Rust source without a parser, for the OS guards of ci-guards.ts: which files the out-of-line modules a file
// declares live in. Brackets are ci-rust-brackets.ts's, and where the item an attribute applies to ends ci-rust-extent.ts's.
import type {Range} from './ci-lines.ts'
import {tokens} from './ci-rust-tokens.ts'

/** An out-of-line module declaration: `mod unix;`, `pub(crate) mod windows;`. */
const moduleDeclaration = /^\s*(?:pub(?:\([^)]*\))?\s+)?mod\s+(\w+)\s*;/u

/** A crate root, whose modules live beside it: lib.rs, main.rs, build.rs, a test, example, bench or binary. */
const crateRoot = /(?:^|\/)(?:lib|main|build)\.rs$|(?:^|\/)(?:tests|examples|benches|src\/bin)\/[^/]+\.rs$/u

/**
 * The inline modules (`mod platform { … }`) around each line of `lines` that declares an out-of-line module, outermost
 * first: Rust finds `mod console;` inside `mod platform { … }` in `platform/console.rs`.
 */
function enclosingModules(lines: readonly string[]): Map<number, string[]> {
  const all = [...tokens(lines, {line: 0, column: 0})]
  const open: (string | undefined)[] = []
  const found = new Map<number, string[]>()
  for (const [index, {text, line}] of all.entries()) {
    const module = all[index - 2]?.text === 'mod' ? all[index - 1]?.text : undefined
    if (text === '{') open.push(module)
    else if (text === '}') open.pop()
    else if (text === ';' && module !== undefined) {
      found.set(
        line,
        open.filter(name => name !== undefined),
      )
    }
  }
  return found
}

/**
 * The files, as globs, of the out-of-line modules declared in `ranges` of a Rust file: each module's file and its own
 * submodules. A module with a `#[path]` is a file other crates name too, so it isn't followed.
 */
export function moduleFiles(path: string, lines: readonly string[], ranges: readonly Range[]): string[] {
  const name = path.slice(path.lastIndexOf('/') + 1)
  const parent = path.slice(0, path.lastIndexOf('/'))
  const directory = name === 'mod.rs' || crateRoot.test(path) ? parent : `${parent}/${name.replace(/\.rs$/u, '')}`
  const enclosing = enclosingModules(lines)
  return ranges.flatMap(({from, to}) => {
    const item = lines.slice(from - 1, to)
    if (item.some(line => /^\s*#\[path\b/u.test(line))) return []
    return item.flatMap((line, offset) => {
      const module = moduleDeclaration.exec(line)?.[1]
      if (module === undefined) return []
      const within = [directory, ...(enclosing.get(from - 1 + offset) ?? [])].join('/')
      return [`${within}/${module}.rs`, `${within}/${module}/**`]
    })
  })
}
