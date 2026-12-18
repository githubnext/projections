// Signature text as tokens, and how alike two texts' tokens are.

import {alignedItems, alignSequences, type AlignLimits} from '@githubnext/projections-renderer-sdk/presentation'
import {membersOf} from './members.js'
import {tokenize} from './tokenize.js'
import {tokenBudget, tokenWorkFactor} from './constants.js'
export {tokenBudget} from './constants.js'
export {tokenize} from './tokenize.js'

/** A table's value at `index`, 0 past its end. */
export const cell = (table: ArrayLike<number>, index: number): number => table[index] ?? 0

/** No limit on aligning tokens or overloads: the callers' budgets bound the work. */
export const unlimited: AlignLimits = {budget: Infinity, maxDistance: Infinity}

/** A step of two token lists merged: a token in both, or only in the before (`removed`) or after (`added`) one. */
export interface TokenStep {
  token: string
  kind: 'same' | 'removed' | 'added'
}

/** Two lists of texts merged by their longest common subsequence (the SDK's `alignSequences`), removals before the additions that replace them. */
function commonSteps(a: readonly string[], b: readonly string[], step: (text: string, kind: TokenStep['kind']) => void): void {
  // The token budget (`tokenSteps`) bounds the work already.
  for (const {op, item} of alignedItems(a, b, alignSequences(a, b, String, unlimited).steps)) step(item, op)
}

/** How many items `a` and `b` start with in common, and how many of the rest they end with. */
function commonEnds(a: readonly string[], b: readonly string[]): [number, number] {
  let start = 0
  while (start < a.length && start < b.length && a[start] === b[start]) start++
  let end = 0
  while (end < a.length - start && end < b.length - start && a[a.length - 1 - end] === b[b.length - 1 - end]) end++
  return [start, end]
}

/**
 * Two token lists merged by their longest common token subsequence. Past the budget of token pairs, they are compared
 * member by member (`membersOf`): the members they start and end with are the same, those between are merged by their
 * longest common subsequence, and each run of changed members is compared token by token. So a change to one property
 * of a long type, or one member of a long union, marks only that. A run of changed members still past the budget keeps
 * its common start and end, and the rest between is one removal and one addition.
 */
export function tokenSteps(a: readonly string[], b: readonly string[]): TokenStep[] {
  const steps: TokenStep[] = []
  // All the token pairs compared, however the members fall: a bound on the work for the longest texts.
  let work = tokenBudget * tokenWorkFactor
  const step = (token: string, kind: TokenStep['kind']) => {
    steps.push({token, kind})
  }
  /** Token by token when the pairs fit the budget and the work left. */
  const byToken = (x: readonly string[], y: readonly string[]): boolean => {
    const cost = x.length * y.length
    if (cost > tokenBudget || cost > work) return false
    work -= cost
    commonSteps(x, y, step)
    return true
  }
  /** Token by token, or their common start and end around one removal and one addition. */
  const trimmed = (x: readonly string[], y: readonly string[]) => {
    if (byToken(x, y)) return
    const [start, end] = commonEnds(x, y)
    for (const token of x.slice(0, start)) step(token, 'same')
    for (const token of x.slice(start, x.length - end)) step(token, 'removed')
    for (const token of y.slice(start, y.length - end)) step(token, 'added')
    for (const token of x.slice(x.length - end)) step(token, 'same')
  }
  if (byToken(a, b)) return steps
  const xs = membersOf(a).map(member => member.join('')),
    ys = membersOf(b).map(member => member.join(''))
  // The members both start and end with are the same, so only those between are compared: one value added to a union of
  // thousands still marks only that value.
  const [start, end] = commonEnds(xs, ys)
  const middle = (members: readonly string[]) => members.slice(start, members.length - end)
  if ((xs.length - start - end) * (ys.length - start - end) > tokenBudget) {
    trimmed(a, b)
    return steps
  }
  work -= (xs.length - start - end) * (ys.length - start - end)
  for (const member of xs.slice(0, start)) for (const token of tokenize(member)) step(token, 'same')
  let removed: string[] = [],
    added: string[] = []
  const flush = () => {
    trimmed(removed, added)
    removed = []
    added = []
  }
  commonSteps(middle(xs), middle(ys), (member, kind) => {
    if (kind === 'same') {
      flush()
      for (const token of tokenize(member)) step(token, 'same')
    } else {
      // One by one: a member's tokens can outnumber the arguments a call takes.
      const run = kind === 'removed' ? removed : added
      for (const token of tokenize(member)) run.push(token)
    }
  })
  flush()
  for (const member of xs.slice(xs.length - end)) for (const token of tokenize(member)) step(token, 'same')
  return steps
}

/** How alike two texts' tokens are: twice their common tokens (`tokenSteps`) over all of theirs, 1 for the same text. */
export function tokenSimilarity(before: string, after: string): number {
  if (before === after) return 1
  const a = tokenize(before),
    b = tokenize(after)
  if (!a.length || !b.length) return 0
  const same = tokenSteps(a, b).filter(step => step.kind === 'same').length
  return (2 * same) / (a.length + b.length)
}
