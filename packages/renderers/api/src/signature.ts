import type {Entity} from '@githubnext/projections-schemas'
import {mergeOverloads} from './overload-merge.js'
import {overloadsOf} from './overloads.js'
import {cell, commonTable, tokenBudget, tokenize} from './tokens.js'

export type Side = 'before' | 'after'

/** A run of signature text: in both revisions, or only in the before or after one. */
export interface Segment {
  text: string
  kind: 'same' | 'removed' | 'added'
}

/** A run of one revision's signature, marked when the other revision lacks it. */
export interface Token {
  text: string
  changed: boolean
}

/**
 * Two signatures merged into one sequence of shared, removed and added runs,
 * following their longest common token subsequence; removals come before the
 * additions that replace them. A signature of overloads is merged overload by
 * overload, each matched to its most alike (see `mergeOverloads`), so a change
 * to one of many marks only that one. Signatures (or overloads) too long to
 * compare cheaply are one removal and one addition.
 */
export function signatureSegments(before: string, after: string): Segment[] {
  const segments: Segment[] = []
  const push = (text: string, kind: Segment['kind']) => {
    const last = segments.at(-1)
    if (last?.kind === kind) last.text += text
    else if (text) segments.push({text, kind})
  }
  const a = overloadsOf(before),
    b = overloadsOf(after)
  if (a.length === 1 && b.length === 1) {
    tokenSegments(before, after, push)
    return segments
  }
  let anyBefore = false,
    anyAfter = false
  for (const step of mergeOverloads(a, b)) {
    // Each revision's separator before its overload, when an overload came before it in that revision.
    const was = step.before && anyBefore ? step.before.separator : undefined,
      now = step.after && anyAfter ? step.after.separator : undefined
    if (was !== undefined && was === now) push(was, 'same')
    else {
      if (was !== undefined) push(was, 'removed')
      if (now !== undefined) push(now, 'added')
    }
    if (step.before && step.after) tokenSegments(step.before.text, step.after.text, push)
    else if (step.before) push(step.before.text, 'removed')
    else push(step.after.text, 'added')
    anyBefore ||= step.before !== undefined
    anyAfter ||= step.after !== undefined
  }
  return segments
}

/**
 * Two texts merged by their longest common token subsequence. Their common start and end are shared as they are, so
 * one value added to a long union marks only that value, however long the rest. When what lies between is too long to
 * compare token by token, it is compared by members (runs of tokens up to each `|` or `,`), so a union's or a list's
 * values still match one by one; past the budget even so, it is one removal and one addition.
 */
function tokenSegments(before: string, after: string, push: (text: string, kind: Segment['kind']) => void): void {
  // The same text is the same, however long.
  if (before === after) {
    push(before, 'same')
    return
  }
  const a = tokenize(before),
    b = tokenize(after)
  if (merge(a, b, push)) return
  const members = (tokens: readonly string[]) => runsEndingAt(tokens, token => token === '|' || token === ',')
  if (merge(members(a), members(b), push)) return
  push(before, 'removed')
  push(after, 'added')
}

/**
 * Two sequences of units merged: their common start and end as they are, and what lies between by its longest common
 * subsequence. False, pushing nothing, when what lies between is past the budget.
 */
function merge(a: readonly string[], b: readonly string[], push: (text: string, kind: Segment['kind']) => void): boolean {
  let start = 0
  while (start < a.length && start < b.length && a[start] === b[start]) start++
  let end = 0
  while (end < a.length - start && end < b.length - start && a[a.length - 1 - end] === b[b.length - 1 - end]) end++
  if ((a.length - start - end) * (b.length - start - end) > tokenBudget) return false
  // A run only one side has can slide back over the same units before it: it starts where a word does, after a space
  // (`"NEW" | ` rather than `NEW" | "`), when such a place is in reach.
  if (start === a.length - end || start === b.length - end) {
    const run = start === a.length - end ? b : a
    const length = run.length - end - start
    for (let shift = 1; shift <= start && run[start - shift] === run[start - shift + length]; shift++) {
      const from = start - shift
      if (/^\s+$/u.test(run[from - 1] ?? ' ') && !/^\s+$/u.test(run[from] ?? ' ')) {
        end += shift
        start = from
        break
      }
    }
  }
  push(a.slice(0, start).join(''), 'same')
  commonSegments(a.slice(start, a.length - end), b.slice(start, b.length - end), push)
  push(a.slice(a.length - end).join(''), 'same')
  return true
}

/** Tokens joined into runs, each ending at a token `ends` (or the last). */
function runsEndingAt(tokens: readonly string[], ends: (token: string) => boolean): string[] {
  const result: string[] = []
  let run = ''
  for (const token of tokens) {
    run += token
    if (ends(token)) {
      result.push(run)
      run = ''
    }
  }
  if (run) result.push(run)
  return result
}

/** Two sequences of units merged by their longest common subsequence, removals before the additions that replace them. */
function commonSegments(a: readonly string[], b: readonly string[], push: (text: string, kind: Segment['kind']) => void): void {
  const width = b.length + 1
  const table = commonTable(a, b, (x, y) => x === y)
  let i = 0,
    j = 0
  for (let x = a[i], y = b[j]; x !== undefined || y !== undefined; x = a[i], y = b[j]) {
    if (x !== undefined && x === y) {
      push(x, 'same')
      i++
      j++
    } else if (x !== undefined && (y === undefined || cell(table, (i + 1) * width + j) >= cell(table, i * width + j + 1))) {
      push(x, 'removed')
      i++
    } else if (y !== undefined) {
      push(y, 'added')
      j++
    }
  }
}

/** One revision's signature as runs, marking what the other revision lacks. */
export function signatureTokens(segments: readonly Segment[], side: Side): Token[] {
  const own = side === 'before' ? 'removed' : 'added'
  return segments
    .filter(segment => segment.kind === 'same' || segment.kind === own)
    .map(segment => ({text: segment.text, changed: segment.kind !== 'same'}))
}

/**
 * How a changed signature reads best: `inline`, one line with removed and
 * added runs in place, when it mostly survives (or only gains or loses one
 * run); `split`, a removed line above an added line, when most of it is
 * rewritten.
 */
export function signatureLayout(segments: readonly Segment[]): 'inline' | 'split' {
  const length = (kind: Segment['kind']) => segments.reduce((sum, segment) => (segment.kind === kind ? sum + segment.text.length : sum), 0)
  const same = length('same')
  if (!same) return 'split'
  const changes = segments.filter(segment => segment.kind !== 'same').length
  return changes <= 1 || same >= Math.max(same + length('removed'), same + length('added')) / 2 ? 'inline' : 'split'
}

export function signatureOf(entity: Entity): string {
  return typeof entity.data?.signature === 'string' ? entity.data.signature : entity.kind
}

/**
 * Where a signature may wrap: the spaces after a `,` in its parameter list (or at its top level), before and after `→`,
 * and around a top-level `|` or `&`, so a parameter, a response or a union member moves to the next line whole.
 */
export function parameterBreaks(text: string): number[] {
  const breaks: number[] = []
  let depth = 0,
    quoted = false,
    escaped = false
  for (const [index, character] of text.split('').entries()) {
    if (quoted) {
      if (escaped) escaped = false
      else if (character === '\\') escaped = true
      else if (character === '"') quoted = false
      continue
    }
    if (character === '"') quoted = true
    else if ('([{<'.includes(character)) depth++
    // `->` and `=>` are arrows, not closing brackets.
    else if (')]}>'.includes(character) && !(character === '>' && '-='.includes(text[index - 1] ?? ''))) {
      depth = Math.max(0, depth - 1)
    } else if (character === ' ') {
      const previous = text[index - 1],
        next = text[index + 1]
      if (
        (previous === ',' && depth <= 1) ||
        previous === '→' ||
        next === '→' ||
        (depth === 0 && (previous === '|' || previous === '&' || next === '|' || next === '&'))
      ) {
        breaks.push(index)
      }
    }
  }
  return breaks
}

/**
 * Runs cut into the parts between `breaks` (indices of spaces in their joined text, which no part holds): each part
 * the pieces of the runs it covers, in order.
 */
export function partsAt<T extends {text: string}>(runs: readonly T[], breaks: readonly number[]): T[][] {
  const parts: T[][] = []
  let part: T[] = []
  let offset = 0
  const pending = [...breaks]
  for (const run of runs) {
    let from = 0
    for (let at = pending[0]; at !== undefined && at < offset + run.text.length; at = pending[0]) {
      pending.shift()
      if (at - offset > from) part.push({...run, text: run.text.slice(from, at - offset)})
      parts.push(part)
      part = []
      from = at - offset + 1
    }
    if (from < run.text.length) part.push({...run, text: run.text.slice(from)})
    offset += run.text.length
  }
  parts.push(part)
  return parts
}
