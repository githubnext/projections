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
import {goBuildLines} from '../constants.ts'

/** Names that make a `cfg` an OS guard, standing alone: not in a feature string such as "unix-sockets". */
const osTerm = /(?<![\w"-])(?:windows|unix|target_os|target_family)(?![\w"-])/u
const innerGuard = /^\s*#!\[cfg\(/u
const outerGuard = /^\s*#\[cfg\(/u
/** A Go build constraint (the file's first lines) naming an OS. */
const goBuild = /^\/\/go:build .*\b(?:windows|linux|darwin|freebsd|openbsd|netbsd|dragonfly|unix|android|ios|solaris|aix|plan9)\b/mu

/** Where a balanced run of brackets that opens on `line` at `column` closes: its line and column. */
function closing(lines: readonly string[], line: number, column: number, open: string, close: string): {line: number; column: number} {
  let depth = 0
  for (let index = line; index < lines.length; index++) {
    const text = lines[index] ?? ''
    let quoted = false
    for (let at = index === line ? column : 0; at < text.length; at++) {
      const char = text[at]
      if (quoted) {
        if (char === '\\') at++
        else if (char === '"') quoted = false
      } else if (char === '"') quoted = true
      else if (char === '/' && text[at + 1] === '/') break
      else if (char === open) depth++
      else if (char === close && --depth === 0) return {line: index, column: at}
    }
  }
  return {line: lines.length - 1, column: 0}
}

/** The line the item an attribute applies to ends on (its block's closing line, or its `;`), from where it ends. */
function itemEnd(lines: readonly string[], {line, column}: {line: number; column: number}): number {
  for (let index = line; index < lines.length; index++) {
    const start = index === line ? column + 1 : 0
    const text = (lines[index] ?? '').slice(start).replace(/\/\/.*$/u, '')
    const brace = text.indexOf('{')
    const semicolon = text.indexOf(';')
    if (semicolon >= 0 && (brace < 0 || semicolon < brace)) return index
    if (brace >= 0) return closing(lines, index, start + brace, '{', '}').line
  }
  return lines.length - 1
}

/** The lines (1-based) a file's OS guards cover. */
export function guardedLines(text: string): Range[] {
  const lines = text.split('\n')
  if (goBuild.test(lines.slice(0, goBuildLines).join('\n'))) return [{from: 1, to: lines.length}]
  const ranges: Range[] = []
  for (let index = 0; index < lines.length; index++) {
    const line = lines[index] ?? ''
    const inner = innerGuard.test(line)
    if (!inner && !outerGuard.test(line)) continue
    const end = closing(lines, index, line.indexOf('('), '(', ')')
    if (!osTerm.test(lines.slice(index, end.line + 1).join('\n'))) continue
    if (inner) return [{from: 1, to: lines.length}]
    ranges.push({from: index + 1, to: itemEnd(lines, end) + 1})
  }
  return ranges
}

const overlaps = (ranges: readonly Range[], guards: readonly Range[]) =>
  ranges.some(range => guards.some(guard => range.from <= guard.to && guard.from <= range.to))

/** Whether a change to a file edits a line its OS guards cover, in either version. */
export function editsGuarded(contents: Contents | undefined, path: string): boolean {
  const before = contents?.before(path)
  const after = contents?.after(path)
  // A new or deleted file is changed whole.
  if (before === undefined || after === undefined) return guardedLines(after ?? before ?? '').length > 0
  const changed = changedLines(contents, path, before, after)
  return overlaps(changed.before, guardedLines(before)) || overlaps(changed.after, guardedLines(after))
}
