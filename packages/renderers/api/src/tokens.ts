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

/** How alike two texts' tokens are: twice their common tokens over all of theirs, 1 for the same text; 0 past the budget. */
export function tokenSimilarity(before: string, after: string): number {
  if (before === after) return 1
  const a = tokenize(before),
    b = tokenize(after)
  if (!a.length || !b.length || a.length * b.length > tokenBudget) return 0
  return (
    (2 *
      cell(
        commonTable(a, b, (x, y) => x === y),
        0,
      )) /
    (a.length + b.length)
  )
}
