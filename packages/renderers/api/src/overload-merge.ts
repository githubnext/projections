// Two lists of a signature's overloads merged overload by overload.
import type {Overload} from './overloads.js'
import {cell, commonTable, tokenSimilarity, tokenize} from './tokens.js'

/** Two overloads at least this alike (`tokenSimilarity`) are one overload changed, rather than one removed and one added. */
const overloadSimilarity = 0.5
/** Above this many pairs of overloads that changed, or token pairs between them, they are matched by equality alone. */
const overloadBudget = 10_000
const similarityBudget = 2_000_000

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
  const tokens = (list: readonly Overload[]) => list.reduce((sum, overload) => sum + tokenize(overload.text).length, 0)
  if (!from.length || !to.length || from.length * to.length > overloadBudget || tokens(from) * tokens(to) > similarityBudget) {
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
