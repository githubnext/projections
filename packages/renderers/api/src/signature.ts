import type {Entity} from '@githubnext/projections-schemas'
import {mergeOverloads} from './overload-merge.js'
import {overloadsOf} from './overloads.js'
import {tokenSteps, tokenize} from './tokens.js'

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
 * compare token by token are compared member by member, so a change to one
 * property of a long type marks only that property.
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

/** Two texts merged by their longest common token subsequence, or, when long, member by member (`tokenSteps`). */
function tokenSegments(before: string, after: string, push: (text: string, kind: Segment['kind']) => void): void {
  // The same text is the same, however long.
  if (before === after) {
    push(before, 'same')
    return
  }
  for (const step of tokenSteps(tokenize(before), tokenize(after))) push(step.token, step.kind)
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
