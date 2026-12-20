// How far each point of an edit graph is from its end, for an alignment's walk (align.ts): by Myers' search, round by
// round, or, where that would cost more, by a table of every point.
/**
 * One round of Myers' search: for each diagonal `k` (a point's `i - j`) of the round's parity, the least `i` on it from
 * which the end is at most the round's number of edits away, or -1 when none is. Such points run from there to the
 * diagonal's end, since a step down a diagonal never lengthens the rest of the way.
 */
interface Frontier {
  /** The first diagonal the round holds; it holds every other one from there. */
  low: number
  /** For `low` and every other diagonal after it, the least `i`, or -1. */
  least: Int32Array
}

/** The least `i` on diagonal `k` within a round's edits of the end, or `Infinity` when no point is. */
function leastOn(frontier: Frontier | undefined, k: number): number {
  const offset = k - (frontier?.low ?? k)
  if (!frontier || offset < 0 || offset % 2 !== 0) return Infinity
  const least = frontier.least[offset / 2] ?? -1
  return least < 0 ? Infinity : least
}

/** How far the points of an edit graph are from its end. */
export interface Distances {
  /** The start's distance from the end: how many edits the alignment makes. */
  start: number
  /** Whether (i, j) is at most `d` edits from the end. */
  within: (d: number, i: number, j: number) => boolean
}

/**
 * Myers' search, from the end of the edit graph back towards its start: adds rounds to `rounds` (round `d` holding the
 * points at most `d` edits from the end) until one reaches the start, and says whether one did within `limit` edits.
 */
function search(a: Int32Array, b: Int32Array, limit: number, rounds: Frontier[]): boolean {
  const n = a.length
  const m = b.length
  const end = n - m
  for (let round = rounds.length; round <= limit; round++) {
    // The diagonals a round reaches share its parity and lie within the graph, from -m to n.
    const low = Math.max(end - round, -m + ((end - round + m) & 1))
    const high = Math.min(end + round, n - ((n - end - round) & 1))
    const least = new Int32Array(Math.max(0, (high - low) / 2 + 1)).fill(-1)
    const previous = rounds[round - 1]
    for (let k = low; k <= high; k += 2) {
      // A point (i, j) needs 0 <= i <= n and 0 <= j = i - k <= m.
      const first = Math.max(0, k)
      const last = Math.min(n, m + k)
      let i = round === 0 ? n : leastOn(rounds[round - 2], k)
      // A removal from (i, j) steps to (i + 1, j), on diagonal k + 1; an addition to (i, j + 1), on k - 1.
      const removal = Math.max(leastOn(previous, k + 1) - 1, first)
      if (removal + 1 <= n && removal - k <= m) i = Math.min(i, removal)
      const addition = Math.max(leastOn(previous, k - 1), first)
      if (addition - k + 1 <= m && addition <= n) i = Math.min(i, addition)
      if (i > last) continue
      while (i > 0 && i - k > 0 && a[i - 1] === b[i - k - 1]) i--
      least[(k - low) / 2] = i
    }
    rounds.push({low, least})
    if (leastOn(rounds[round], 0) === 0) return true
  }
  return false
}

/** The distances a search that reached the start found. */
const searchedDistances = (rounds: readonly Frontier[]): Distances => ({
  start: rounds.length - 1,
  within: (d, i, j) => d >= 0 && leastOn(rounds[d], i - j) <= i,
})

/** Every point's distance from the end, in a table: how many items the sequences from it on keep in common. */
function tableDistances(a: Int32Array, b: Int32Array): Distances {
  const n = a.length
  const m = b.length
  const width = m + 1
  const common = new Uint32Array((n + 1) * width)
  const at = (i: number, j: number) => common[i * width + j] ?? 0
  for (let i = n - 1; i >= 0; i--) {
    for (let j = m - 1; j >= 0; j--) {
      common[i * width + j] = a[i] === b[j] ? at(i + 1, j + 1) + 1 : Math.max(at(i + 1, j), at(i, j + 1))
    }
  }
  const distance = (i: number, j: number) => n - i + (m - j) - 2 * at(i, j)
  return {start: distance(0, 0), within: (d, i, j) => distance(i, j) <= d}
}

/**
 * How far each point of the edit graph of `a` and `b`, neither empty, is from its end, or `undefined` when its start is
 * more than `limit` edits away. Myers' search takes about `n + m` steps a round, and by round `d` holds about `d² / 2`
 * slots; the table of every point takes and holds `n × m`. It searches while that is quicker than the table, then
 * takes whichever holds less: the table, or the search on to `limit`. So it never holds more than the table would,
 * however lopsided the sequences, nor, within a limit, more than the search would.
 */
export function distances(a: Int32Array, b: Int32Array, limit: number): Distances | undefined {
  const cells = a.length * b.length
  const quicker = Math.min(limit, Math.floor(cells / (a.length + b.length)))
  const rounds: Frontier[] = []
  if (search(a, b, quicker, rounds)) return searchedDistances(rounds)
  if (quicker === limit) return undefined
  const furthest = Math.min(limit, a.length + b.length)
  if (cells <= (furthest * furthest) / 2) {
    const table = tableDistances(a, b)
    return table.start <= limit ? table : undefined
  }
  return search(a, b, limit, rounds) ? searchedDistances(rounds) : undefined
}
