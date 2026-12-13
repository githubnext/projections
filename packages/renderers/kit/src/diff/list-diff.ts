// An ordered diff of two lists of prose items (`listDiff`): each item kept, removed or added in list order, and a
// removed item paired with the added one that rewords it.
import {wordDiff} from '@githubnext/projections-renderer-sdk/presentation'
import {listDiffMaxItems, listPairComparisons, listPairedShare} from '../constants.js'

/** One item of `listDiff`, in list order. */
export interface ListDiffItem {
  /** React key: unique within the diff and the same on every render of the same lists. */
  key: string
  /**
   * `same` for an item both lists have, `added` or `removed` for one only After or Before has, `modified` for a
   * Before item reworded as an After one (`was`).
   */
  op: 'same' | 'added' | 'removed' | 'modified'
  /** The item's text: After's, or a removed item's Before text. */
  text: string
  /** A modified item's Before text. */
  was?: string
}

/** One step of aligning two lists (`alignItems`): an item both keep, or one only Before or After has. */
interface Step {
  op: 'same' | 'removed' | 'added'
  text: string
}

const wordCharacter = /[\p{L}\p{N}]/gu
const wordLength = (text: string) => text.match(wordCharacter)?.length ?? 0

/**
 * How alike two items read, 0 to 1: the share of the shorter one's word characters a word diff of the two keeps, so an
 * item reworded and cut short (or extended) still reads as the same item. Items too long to word-diff read as unlike.
 */
export function itemLikeness(before: string, after: string): number {
  const runs = wordDiff(before, after)
  const shorter = Math.min(wordLength(before), wordLength(after))
  if (!runs || shorter === 0) return 0
  const kept = runs.filter(run => run.op === 'same').reduce((sum, run) => sum + wordLength(run.text), 0)
  return kept / shorter
}

/**
 * The two lists aligned item by item, in order: a longest common subsequence of equal items kept, each other item
 * removed (Before's) or added (After's), a stretch's removed items before its added ones. Lists longer than `limit`
 * (`listDiffMaxItems` by default) are aligned only where they start and end alike.
 */
export function alignItems(before: readonly string[], after: readonly string[], limit = listDiffMaxItems): Step[] {
  if (before.length > limit || after.length > limit) return alignEnds(before, after)
  const width = after.length + 1
  const lengths = new Uint32Array((before.length + 1) * width)
  // How many items the lists from `i` and `j` on keep in common.
  const common = (i: number, j: number) => lengths[i * width + j] ?? 0
  for (let i = before.length - 1; i >= 0; i--) {
    for (let j = after.length - 1; j >= 0; j--) {
      lengths[i * width + j] = before[i] === after[j] ? common(i + 1, j + 1) + 1 : Math.max(common(i + 1, j), common(i, j + 1))
    }
  }
  const steps: Step[] = []
  let i = 0
  let j = 0
  for (let was = before[i], now = after[j]; was !== undefined || now !== undefined; was = before[i], now = after[j]) {
    if (was !== undefined && was === now) {
      steps.push({op: 'same', text: was})
      i++
      j++
    } else if (was !== undefined && (now === undefined || common(i + 1, j) >= common(i, j + 1))) {
      steps.push({op: 'removed', text: was})
      i++
    } else if (now !== undefined) {
      steps.push({op: 'added', text: now})
      j++
    }
  }
  return steps
}

/** The lists kept where they start and end alike, everything between removed then added: for lists too long to align. */
function alignEnds(before: readonly string[], after: readonly string[]): Step[] {
  let start = 0
  while (start < before.length && start < after.length && before[start] === after[start]) start++
  let end = 0
  while (end < before.length - start && end < after.length - start && before.at(-1 - end) === after.at(-1 - end)) end++
  return [
    ...before.slice(0, start).map(text => ({op: 'same' as const, text})),
    ...before.slice(start, before.length - end).map(text => ({op: 'removed' as const, text})),
    ...after.slice(start, after.length - end).map(text => ({op: 'added' as const, text})),
    ...before.slice(before.length - end).map(text => ({op: 'same' as const, text})),
  ]
}

/** How many word-diff comparisons `pairRewords` may still make, across every stretch of one `listDiff`. */
interface PairBudget {
  left: number
}

/**
 * In one stretch of changes, which removed item each added one rewords, in order: for each added item, the removed
 * item after the last one paired that reads most alike it, if at least `listPairedShare` alike (`itemLikeness`). Pairs
 * never cross, so the list keeps its order. Each comparison spends one of `budget`'s (`listPairComparisons` by
 * default); once it is spent, the items left aren't paired. Returns, per added item, the removed item's index or -1.
 */
export function pairRewords(
  removed: readonly string[],
  added: readonly string[],
  budget: PairBudget = {left: listPairComparisons},
): number[] {
  let after = 0
  return added.map(text => {
    let best = -1
    let likeness = listPairedShare
    removed.forEach((was, index) => {
      if (index < after || budget.left <= 0) return
      budget.left--
      const alike = itemLikeness(was, text)
      if (alike >= likeness) [best, likeness] = [index, alike]
    })
    if (best >= 0) after = best + 1
    return best
  })
}

/** A run of aligned steps: one item both lists keep, or a stretch of changes, Before's removed items and After's added. */
type Stretch = {same: string; removed?: never; added?: never} | {same?: never; removed: string[]; added: string[]}

/** The aligned steps as runs: each kept item alone, and each stretch of changes between them together. */
function stretches(steps: readonly Step[]): Stretch[] {
  const runs: Stretch[] = []
  let changes: {removed: string[]; added: string[]} | undefined
  for (const step of steps) {
    if (step.op === 'same') {
      if (changes) runs.push(changes)
      changes = undefined
      runs.push({same: step.text})
      continue
    }
    changes ??= {removed: [], added: []}
    changes[step.op].push(step.text)
  }
  if (changes) runs.push(changes)
  return runs
}

/**
 * The items of two lists in order, each `same`, `added`, `removed` or `modified`: aligned item by item (`alignItems`),
 * then, in each stretch of changes, a removed item paired with the added item that rewords it (`pairRewords`) as one
 * `modified` item with its Before text in `was`. In a stretch, a removed item nothing rewords comes before the added
 * items, and before the reworded item that follows it in Before, so a reworded item takes the place of its old wording. Keys are each item's text
 * and how many times it came before, so they are stable for the same lists.
 */
export function listDiff(before: readonly string[], after: readonly string[]): ListDiffItem[] {
  const items: ListDiffItem[] = []
  const seen = new Map<string, number>()
  const push = (op: ListDiffItem['op'], text: string, was?: string) => {
    const base = `${op}:${was ?? ''}:${text}`
    const count = seen.get(base) ?? 0
    seen.set(base, count + 1)
    items.push({key: `${base}:${count}`, op, text, ...(was !== undefined ? {was} : {})})
  }
  const budget: PairBudget = {left: listPairComparisons}
  for (const stretch of stretches(alignItems(before, after))) {
    if (stretch.same !== undefined) {
      push('same', stretch.same)
      continue
    }
    const {removed, added} = stretch
    const pairs = pairRewords(removed, added, budget)
    const paired = new Set(pairs)
    // Each removed item not paired, up to (not including) `end`, in Before's order.
    let next = 0
    const removedUpTo = (end: number) => {
      for (; next < end; next++) if (!paired.has(next)) push('removed', removed[next] ?? '')
    }
    // The removed item the next pair from `index` on rewords, else past the last: where the removed items before it end.
    const nextPair = (index: number) => pairs.slice(index).find(pair => pair >= 0) ?? removed.length
    added.forEach((text, index) => {
      const pair = pairs[index] ?? -1
      if (pair < 0) {
        removedUpTo(nextPair(index))
        push('added', text)
        return
      }
      removedUpTo(pair)
      push('modified', text, removed[pair])
      next = pair + 1
    })
    removedUpTo(removed.length)
  }
  return items
}
