// Signature text as tokens, and how alike two texts' tokens are.

const tokenPattern = /[\p{L}\p{N}_$]+|\s+|[^\p{L}\p{N}_$\s]/gu
/** Above this many token pairs two texts are compared as wholes. */
export const tokenBudget = 250_000

export function tokenize(text: string): string[] {
  return text.match(tokenPattern) ?? []
}

/** A table's value at `index`, 0 past its end. */
export const cell = (table: ArrayLike<number>, index: number): number => table[index] ?? 0

/**
 * The longest common subsequence of `a` and `b` by `same`, as a table: its length from (i, j) on is
 * `cell(table, i * (b.length + 1) + j)`.
 */
export function commonTable<T>(a: readonly T[], b: readonly T[], same: (x: T, y: T) => boolean): Uint32Array {
  const width = b.length + 1
  const table = new Uint32Array((a.length + 1) * width)
  const columns = [...b.entries()].toReversed()
  for (const [i, x] of [...a.entries()].toReversed()) {
    for (const [j, y] of columns) {
      table[i * width + j] = same(x, y)
        ? cell(table, (i + 1) * width + j + 1) + 1
        : Math.max(cell(table, (i + 1) * width + j), cell(table, i * width + j + 1))
    }
  }
  return table
}

/** A step of two token lists merged: a token in both, or only in the before (`removed`) or after (`added`) one. */
export interface TokenStep {
  token: string
  kind: 'same' | 'removed' | 'added'
}

/** A member of a type ends after these tokens (and the space after them)… */
const memberEnds = new Set([';', ',', '{', '(', '['])
/** …and before these: a closing bracket, a union's or an intersection's next member. */
const memberStarts = new Set(['}', ')', ']', '|', '&'])

/**
 * Tokens cut into members, at every depth: an object type's properties, a parameter list's parameters, a union's or an
 * intersection's members, each with the space after it.
 */
export function membersOf(tokens: readonly string[]): string[][] {
  const members: string[][] = []
  let member: string[] = [],
    ended = false
  for (const token of tokens) {
    if (member.length && ((ended && !/^\s/u.test(token)) || memberStarts.has(token))) {
      members.push(member)
      member = []
      ended = false
    }
    member.push(token)
    if (memberEnds.has(token)) ended = true
  }
  if (member.length) members.push(member)
  return members
}

/** Two lists of texts merged by their longest common subsequence, removals before the additions that replace them. */
function commonSteps(a: readonly string[], b: readonly string[], step: (text: string, kind: TokenStep['kind']) => void): void {
  const width = b.length + 1
  const table = commonTable(a, b, (x, y) => x === y)
  let i = 0,
    j = 0
  for (let x = a[i], y = b[j]; x !== undefined || y !== undefined; x = a[i], y = b[j]) {
    if (x !== undefined && x === y) {
      step(x, 'same')
      i++
      j++
    } else if (x !== undefined && (y === undefined || cell(table, (i + 1) * width + j) >= cell(table, i * width + j + 1))) {
      step(x, 'removed')
      i++
    } else if (y !== undefined) {
      step(y, 'added')
      j++
    }
  }
}

/**
 * Two token lists merged by their longest common token subsequence. Past the budget of token pairs, they are compared
 * member by member (`membersOf`): the members they start and end with are the same, those between are merged by their
 * longest common subsequence, and each run of changed members is compared token by token. So a change to one property of a long type, or one member of a long union, marks only that.
 * A run of changed members still past the budget keeps its common start and end, and the rest between is one removal
 * and one addition.
 */
export function tokenSteps(a: readonly string[], b: readonly string[]): TokenStep[] {
  const steps: TokenStep[] = []
  // All the token pairs compared, however the members fall: a bound on the work for the longest texts.
  let work = tokenBudget * 4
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
    let start = 0
    while (start < x.length && start < y.length && x[start] === y[start]) start++
    for (const token of x.slice(0, start)) step(token, 'same')
    let end = 0
    while (end < x.length - start && end < y.length - start && x[x.length - 1 - end] === y[y.length - 1 - end]) end++
    for (const token of x.slice(start, x.length - end)) step(token, 'removed')
    for (const token of y.slice(start, y.length - end)) step(token, 'added')
    for (const token of x.slice(x.length - end)) step(token, 'same')
  }
  if (byToken(a, b)) return steps
  const xs = membersOf(a).map(member => member.join('')),
    ys = membersOf(b).map(member => member.join(''))
  // The members both start and end with are the same, so only those between are compared: one value added to a union of
  // thousands still marks only that value.
  let start = 0
  while (start < xs.length && start < ys.length && xs[start] === ys[start]) start++
  let end = 0
  while (end < xs.length - start && end < ys.length - start && xs[xs.length - 1 - end] === ys[ys.length - 1 - end]) end++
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
  commonSteps(
    middle(xs),
    middle(ys),
    (member, kind) => {
      if (kind === 'same') {
        flush()
        for (const token of tokenize(member)) step(token, 'same')
      } else {
        // One by one: a member's tokens can outnumber the arguments a call takes.
        const run = kind === 'removed' ? removed : added
        for (const token of tokenize(member)) run.push(token)
      }
    },
  )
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
