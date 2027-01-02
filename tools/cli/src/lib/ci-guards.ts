// Whether a change edits code guarded for one operating system, for the `osGuarded` predicate of .github/ci-rules.json
// (ci-rules.ts). A guard is often far from the line a change edits, so Git's hunks don't show it: an edit deep inside a
// `#![cfg(windows)]` file or a `#[cfg(windows)] mod` is still Windows-only code. This reads the whole file, before and
// after, finds what each OS guard covers, and asks whether a changed line falls inside:
//
// - the whole file, under a Rust inner attribute (`#![cfg(windows)]`) or a Go build constraint naming an OS;
// - a Rust item under an outer attribute naming an OS (`#[cfg(unix)]`, `#[cfg(any(target_os = "linux", …))]`,
//   `#[cfg(not(windows))]`), from the attribute to the end of the item: its block, or its `;`.
//
// Code that tests the OS in an expression (`cfg!(windows)`, `process.platform`) is the `contains` predicate's, which
// reads the changed lines (ci-lines.ts).
import type {Contents} from './ci-files.ts'
import {changedLines, type Range} from './ci-lines.ts'
import {closing} from './ci-rust-brackets.ts'
import {moduleFiles} from './ci-rust.ts'
import {itemEnd} from './ci-rust-extent.ts'
import {cfgAttributes} from './ci-rust-attributes.ts'
import {goBuildLines} from '../constants.ts'

/** Names that make a `cfg` an OS guard, standing alone: not in a feature string such as "unix-sockets". */
const osTerm = /(?<![\w"-])(?:windows|unix|target_os|target_family)(?![\w"-])/u
/** A Go build constraint (the file's first lines) naming an OS. */
const goBuild = /^\/\/go:build .*\b(?:windows|linux|darwin|freebsd|openbsd|netbsd|dragonfly|unix|android|ios|solaris|aix|plan9)\b/mu

/** A file's OS guards: whether one covers it whole, and the items outer guards cover. */
function guards(text: string): {whole: boolean; items: Range[]} {
  const lines = text.split('\n')
  if (goBuild.test(lines.slice(0, goBuildLines).join('\n'))) return {whole: true, items: []}
  const items: Range[] = []
  // Read as code: an attribute in a comment or a string guards nothing.
  for (const {line: index, open, inner, scope} of cfgAttributes(lines)) {
    const end = closing(lines, open, '(', ')')
    if (!osTerm.test(lines.slice(index, end.line + 1).join('\n'))) continue
    // An inner guard covers the block it's in (an inline module's), or at the file's level, the file.
    if (inner && !scope) return {whole: true, items: []}
    if (scope) {
      items.push({from: scope.from + 1, to: scope.to + 1})
      continue
    }
    items.push({from: index + 1, to: itemEnd(lines, {line: end.line, column: end.column + 1}) + 1})
  }
  return {whole: false, items}
}

/** The lines (1-based) a file's OS guards cover. */
export function guardedLines(text: string): Range[] {
  const found = guards(text)
  return found.whole ? [{from: 1, to: text.split('\n').length}] : found.items
}

const overlaps = (ranges: readonly Range[], covered: readonly Range[]) =>
  ranges.some(range => covered.some(guard => range.from <= guard.to && guard.from <= range.to))

/** Whether a change to a file edits a line its OS guards cover, in either version. */
export function editsGuarded(contents: Contents | undefined, path: string): boolean {
  const before = contents?.before(path)
  const after = contents?.after(path)
  // A new or deleted file is changed whole.
  if (before === undefined || after === undefined) return guardedLines(after ?? before ?? '').length > 0
  const changed = changedLines(contents, path, before, after)
  return overlaps(changed.before, guardedLines(before)) || overlaps(changed.after, guardedLines(after))
}

/**
 * The files of the out-of-line modules a Rust file declares under an item's OS guard (`#[cfg(unix)] mod unix;`), as
 * globs: each module's file and its own submodules, guarded whole though nothing in them says so. A file guarded whole
 * (a `#![cfg(windows)]` test) isn't followed: its `mod support;` is a helper other crates share; nor is a `#[path]`.
 */
export function guardedModules(path: string, text: string): string[] {
  return moduleFiles(path, text.split('\n'), guards(text).items)
}
