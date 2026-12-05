// A signature's overloads, and two lists of them merged overload by overload.
import {cell, commonTable, tokenSimilarity} from './tokens.js'

/** One overload of a signature (`f(a: string): string; f(a: number): number`), with the separator before it. */
export interface Overload {
  text: string
  /** What separates it from the overload before it; empty for the first. */
  separator: string
}

/** Brackets that open and close a nesting level; a `>` after `=` or `-` is an arrow (`=>`, `->`) and closes nothing. */
const opening = new Set(['(', '[', '{', '<'])
const closing = new Set([')', ']', '}'])

/**
 * A signature's overloads: the parts between `;` or line breaks outside brackets and double-quoted or backticked text
 * (an object type's members, `{ a: string; b: number }`, stay in their overload). A single quote is as likely a lifetime
 * (`&'a str`) as a string, so it quotes nothing. One overload for a signature without any.
 */
export function overloadsOf(signature: string): Overload[] {
  const overloads: Overload[] = []
  let depth = 0,
    quote = '',
    start = 0,
    separator = '',
    previous = ''
  for (const match of signature.matchAll(/\\.|[;\n]\s*|[\s\S]/gu)) {
    const [text] = match
    const character = text[0] ?? ''
    if (quote) {
      if (character === quote) quote = ''
    } else if (character === '"' || character === '`') quote = character
    else if (opening.has(character)) depth++
    else if (closing.has(character) || (character === '>' && previous !== '=' && previous !== '-')) depth = Math.max(0, depth - 1)
    else if (depth === 0 && (character === ';' || character === '\n') && match.index + text.length < signature.length) {
      overloads.push({text: signature.slice(start, match.index), separator})
      separator = text
      start = match.index + text.length
    }
    previous = text.at(-1) ?? ''
  }
  overloads.push({text: signature.slice(start), separator})
  return overloads
}

/** Two overloads at least this alike (`tokenSimilarity`) are one overload changed, rather than one removed and one added. */
const overloadSimilarity = 0.5
/** Above this many pairs of overloads that changed, they are matched by equality alone. */
const overloadBudget = 10_000

/** A step of two overload lists merged: an overload in both (the same or changed), or in only one. */
export type OverloadStep =
  | {before: Overload; after: Overload}
  | {before: Overload; after?: undefined}
  | {before?: undefined; after: Overload}

/**
 * Overloads that changed between two that stayed the same, merged in order: the alignment that pairs the most alike
 * (`overloadSimilarity` or more, the greatest total likeness), each removal before the addition after it.
 */
function changedOverloads(from: readonly Overload[], to: readonly Overload[]): OverloadStep[] {
  if (!from.length || !to.length || from.length * to.length > overloadBudget) {
    return [...from.map(before => ({before})), ...to.map(after => ({after}))]
  }
  const like = from.map(x => to.map(y => tokenSimilarity(x.text, y.text)))
  const alike = (i: number, j: number) => like[i]?.[j] ?? 0
  const columns = to.length + 1
  const best = new Float64Array((from.length + 1) * columns)
  const paired = (i: number, j: number) => (alike(i, j) >= overloadSimilarity ? alike(i, j) + cell(best, (i + 1) * columns + j + 1) : -1)
  for (let i = from.length - 1; i >= 0; i--) {
    for (let j = to.length - 1; j >= 0; j--) {
      best[i * columns + j] = Math.max(paired(i, j), cell(best, (i + 1) * columns + j), cell(best, i * columns + j + 1))
    }
  }
  const steps: OverloadStep[] = []
  let i = 0,
    j = 0
  for (let before = from[i], after = to[j]; before || after; before = from[i], after = to[j]) {
    const here = cell(best, i * columns + j)
    if (before && after && paired(i, j) === here) {
      steps.push({before, after})
      i++
      j++
    } else if (before && (!after || here === cell(best, (i + 1) * columns + j))) {
      steps.push({before})
      i++
    } else if (after) {
      steps.push({after})
      j++
    }
  }
  return steps
}

/**
 * Two lists of overloads merged in order: the same overloads first (their longest common subsequence), then, between
 * them, the changed ones paired by likeness (`changedOverloads`), so a change to one overload of many is that overload
 * changed rather than the whole list rewritten.
 */
export function mergeOverloads(a: readonly Overload[], b: readonly Overload[]): OverloadStep[] {
  const width = b.length + 1
  const same = (x: Overload, y: Overload) => x.text === y.text
  const table = commonTable(a, b, same)
  const steps: OverloadStep[] = []
  let removed: Overload[] = [],
    added: Overload[] = []
  let i = 0,
    j = 0
  for (let before = a[i], after = b[j]; before || after; before = a[i], after = b[j]) {
    if (before && after && same(before, after)) {
      steps.push(...changedOverloads(removed, added), {before, after})
      removed = []
      added = []
      i++
      j++
    } else if (before && (!after || cell(table, (i + 1) * width + j) >= cell(table, i * width + j + 1))) {
      removed.push(before)
      i++
    } else if (after) {
      added.push(after)
      j++
    }
  }
  steps.push(...changedOverloads(removed, added))
  return steps
}
