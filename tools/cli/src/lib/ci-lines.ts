// The lines a change to a file changed, for the CI rules' predicates that read a file's change (ci-rules.ts): Git's
// `-U0` hunks when known, else one region from the first line that differs to the last. `contains` reads those lines
// with three around them (changedText); `osGuarded` asks whether they fall inside an OS guard (ci-guards.ts).
import type {Contents} from './ci-files.ts'
import {hunkContext} from '../constants.ts'

/** Lines of a file, 1-based and inclusive. */
export interface Range {
  from: number
  to: number
}

/** The changed lines of a file's two versions: removed or replaced lines of the old, added lines of the new. */
export interface ChangedLines {
  before: Range[]
  after: Range[]
}

/** The changed lines in Git's `-U0` hunks (`@@ -a,b +c,d @@`). */
export function hunkLines(diff: string): ChangedLines {
  const changed: ChangedLines = {before: [], after: []}
  for (const [, from = '1', count = '1', to = '1', added = '1'] of diff.matchAll(/^@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@/gmu)) {
    const [start, length, next, more] = [Number(from), Number(count), Number(to), Number(added)]
    if (length > 0) changed.before.push({from: start, to: start + length - 1})
    // A pure deletion touches the line it was deleted after, in the new version.
    changed.after.push(more > 0 ? {from: next, to: next + more - 1} : {from: Math.max(next, 1), to: Math.max(next, 1)})
  }
  return changed
}

/** Without Git's hunks, one region: from the first line that differs to the last, in each version. */
export function differingLines(before: string, after: string): ChangedLines {
  const [old, now] = [before.split('\n'), after.split('\n')]
  let start = 0
  while (start < old.length && start < now.length && old[start] === now[start]) start++
  let end = 0
  while (end < old.length - start && end < now.length - start && old[old.length - 1 - end] === now[now.length - 1 - end]) end++
  if (start === old.length && start === now.length) return {before: [], after: []}
  const span = (lines: string[]): Range[] => [{from: start + 1, to: Math.max(start + 1, lines.length - end)}]
  return {before: span(old), after: span(now)}
}

/** A file's changed lines: Git's hunks when the change has them, else the region that differs. */
export function changedLines(contents: Contents | undefined, path: string, before: string, after: string): ChangedLines {
  const diff = contents?.diff?.(path)
  return diff === undefined ? differingLines(before, after) : hunkLines(diff)
}

/** The changed lines of a file with their context, in both versions: what `contains` reads; a new or deleted file whole. */
export function changedText(contents: Contents | undefined, path: string): string | undefined {
  const before = contents?.before(path)
  const after = contents?.after(path)
  if (before === undefined || after === undefined) return after ?? before
  const changed = changedLines(contents, path, before, after)
  const pick = (text: string, ranges: readonly Range[]) => {
    const lines = text.split('\n')
    return ranges.map(range => lines.slice(Math.max(0, range.from - 1 - hunkContext), range.to + hunkContext).join('\n'))
  }
  return [...pick(before, changed.before), ...pick(after, changed.after)].join('\n')
}
