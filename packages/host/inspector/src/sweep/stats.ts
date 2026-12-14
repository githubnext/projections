import type {Sweep, SweepCell, SweepChange, SweepProjection} from '../types.js'
import {countWords, plural} from '../plural.js'
import {botWeight, judgedFrom, noisyFrom, rareUpTo, shortCommit, signalRank, skippedRank} from '../constants.js'

/** How a change reads: its pull request number, else its short commit. */
export function changeLabel(change: Pick<SweepChange, 'number' | 'after'>): string {
  return change.number === null ? change.after.slice(0, shortCommit) : `#${change.number}`
}

/**
 * A cell's summary in words: "3 changes, 2 steps", and whether only versions moved; for a change that added or removed
 * what the projection describes, or lacked it on both sides (its `presence`), that.
 */
export function cellSummary(cell: Pick<SweepCell, 'status' | 'changes' | 'steps' | 'versionOnly' | 'presence'>): string {
  if (cell.status === 'failed') return 'Failed'
  if (cell.presence === 'added') return 'Added in this change'
  if (cell.presence === 'removed') return 'Removed in this change'
  if (cell.presence === 'absent') return 'Not in either revision'
  if (cell.status === 'unchanged') return 'No change'
  return `${plural(cell.changes ?? 0, countWords.change)}, ${plural(cell.steps ?? 0, countWords.step)}${cell.versionOnly ? ', only versions' : ''}`
}

/** Where a cell opens: the Inspector on that pair, with the working tree's projection code. */
export function cellHref(cell: Pick<SweepCell, 'projection' | 'before' | 'after'>): string {
  return `?${new URLSearchParams({view: 'inspect', projection: cell.projection, before: cell.before, after: cell.after})}`
}

/** How often a projection changed across a sweep, and what that suggests. */
export interface ColumnStats {
  /** Changes swept for it so far. */
  swept: number
  /** Changes it changed on, apart from those where only versions moved. */
  changed: number
  /** Of those, the bot changes: each counts a quarter as much when ranking. */
  bots: number
  /** `changed`, with each bot change a quarter of a change. */
  weighted: number
  /** Changes where only versions moved: a dependency or action bump, not a change in what it shows. */
  versionOnly: number
  failed: number
  /**
   * Changes that added or removed what it describes, or lacked it on both sides (a cell's `presence`): every item of
   * such a change shows as added or removed, or there is nothing to compare, which says nothing about how often it
   * changes, so they aren't judged.
   */
  added: number
  removed: number
  absent: number
  /** The median change count among the changes it showed something on. */
  median: number
  /**
   * `noisy`: changes on nearly every change; `rare`: only on a few, structural ones; `quiet`: never, or only on bot
   * changes; `partial`: failed on some, so not judged; `failed`: failed on every one.
   */
  signal: 'noisy' | 'rare' | 'steady' | 'quiet' | 'unknown' | 'partial' | 'failed'
}

/** Whether a cell's change added or removed what the projection describes, or lacked it on both sides: not judged. */
const outside = (cell: SweepCell) => cell.status !== 'failed' && cell.presence !== undefined

/**
 * How a projection fared across a sweep, judged as `explore --sweep` judges it (packages/cli/src/sweep/signal.rs):
 * changes that added or removed what it describes, or lacked it, aren't judged at all, whoever made them; of the rest,
 * a change that only moved versions doesn't count, and a bot change counts a quarter; once enough other changes were
 * judged, changing only on bot changes is quiet.
 */
export function columnStats(projection: string, cells: readonly SweepCell[]): ColumnStats {
  const all = cells.filter(cell => cell.projection === projection)
  const presence = (value: SweepCell['presence']) => all.filter(cell => outside(cell) && cell.presence === value).length
  const mine = all.filter(cell => !outside(cell))
  const changed = mine.filter(cell => cell.status === 'changed' && !cell.versionOnly)
  const versionOnly = mine.filter(cell => cell.status === 'changed' && cell.versionOnly).length
  const counts = changed.map(cell => cell.changes ?? 0).toSorted((a, b) => a - b)
  const median = medianOf(counts)
  const judgedCells = mine.filter(cell => cell.status !== 'failed')
  const judged = judgedCells.length
  const failed = mine.length - judged
  const weight = (cell: SweepCell) => (cell.bot ? botWeight : 1)
  const bots = changed.filter(cell => cell.bot).length
  const others = judged - judgedCells.filter(cell => cell.bot).length
  const weighted = changed.reduce((sum, cell) => sum + weight(cell), 0)
  const of = judgedCells.reduce((sum, cell) => sum + weight(cell), 0)
  const ratio = of ? weighted / of : 0
  // Any failure is said, never read as a projection that showed nothing.
  const [added, removed, absent] = [presence('added'), presence('removed'), presence('absent')]
  const signal = columnSignal({failed, judged, outside: added + removed + absent, changed: changed.length, bots, others, ratio})
  return {swept: all.length, changed: changed.length, bots, weighted, versionOnly, failed, added, removed, absent, median, signal}
}

/** A column's summary and hint, in words. */
export function statsText(stats: ColumnStats): {summary: string; hint?: string} {
  const failed = `Failed ${stats.failed}/${stats.swept}`
  const ran = stats.swept - stats.failed - stats.added - stats.removed - stats.absent
  const changed = stats.failed
    ? `changed in ${stats.changed} of the ${ran} it ran on`
    : `Changed in ${stats.changed} of ${plural(stats.swept, countWords.change)}`
  const presence = [
    stats.added ? `added on ${stats.added}` : '',
    stats.removed ? `removed on ${stats.removed}` : '',
    stats.absent ? `absent on ${stats.absent}` : '',
  ].filter(Boolean)
  const summary =
    stats.signal === 'failed'
      ? failed
      : `${stats.failed ? `${failed} · ` : ''}${changed}${stats.changed ? ` · median ${plural(stats.median, countWords.change)}` : ''}${
          stats.bots ? ` · ${plural(stats.bots, countWords.botUpdate)}` : ''
        }${stats.versionOnly ? ` · only versions on ${stats.versionOnly}` : ''}${presence.length ? ` · ${presence.join(', ')}` : ''}`
  const hint = {
    failed: 'Failed on every change; a failed cell says why',
    partial: "Failed on some changes, so it isn't judged; a failed cell says why",
    noisy: 'Changes on nearly every change; may be noisy',
    rare: 'Rarely changes; shows up for structural work',
    quiet: quietHint(stats),
    steady: undefined,
    unknown: presence.length ? "What it describes isn't on both sides of most of these changes, so it isn't judged" : undefined,
  }[stats.signal]
  return hint ? {summary, hint} : {summary}
}

/**
 * Projections in signal order: structural ones first, then steady, partly failed, noisy, quiet and failed ones; skipped
 * ones last.
 */
export function bySignal(rows: readonly SweepProjection[], cells: readonly SweepCell[]): SweepProjection[] {
  const rank = (row: SweepProjection) => (row.status === 'ready' ? signalRank[columnStats(row.projection, cells).signal] : skippedRank)
  return rows.toSorted(
    (a, b) =>
      rank(a) - rank(b) ||
      columnStats(b.projection, cells).weighted - columnStats(a.projection, cells).weighted ||
      a.projection.localeCompare(b.projection),
  )
}

/**
 * The projections, other than noisy ones, that changed on each change: two or more make a change a good one to
 * show when deciding what to adopt.
 */
export function signalCounts(sweep: Pick<Sweep, 'cells' | 'projections'>): Map<string, number> {
  const noisy = new Set(
    sweep.projections.filter(row => columnStats(row.projection, sweep.cells).signal === 'noisy').map(row => row.projection),
  )
  const counts = new Map<string, number>()
  for (const cell of sweep.cells) {
    if (cell.status === 'changed' && !cell.versionOnly && !outside(cell) && !noisy.has(cell.projection)) {
      counts.set(cell.after, (counts.get(cell.after) ?? 0) + 1)
    }
  }
  return counts
}

/** The middle of sorted counts: the middle one, or the mean of the middle two; 0 for none. */
function medianOf(sorted: readonly number[]): number {
  if (sorted.length === 0) return 0
  const middle = Math.floor(sorted.length / 2)
  return sorted.length % 2 ? sorted[middle]! : (sorted[middle - 1]! + sorted[middle]!) / 2
}

/**
 * A column's signal: partial or failed when any change failed (partial if any other ran); unknown before enough were
 * judged; quiet when nothing changed, or only bot changes did once enough others were judged; else noisy, rare or
 * steady by the weighted share of changes.
 */
function columnSignal(facts: {
  failed: number
  judged: number
  outside: number
  changed: number
  bots: number
  others: number
  ratio: number
}): ColumnStats['signal'] {
  if (facts.failed) return facts.judged + facts.outside ? 'partial' : 'failed'
  if (facts.judged < judgedFrom) return 'unknown'
  if (facts.changed === 0 || (facts.changed === facts.bots && facts.others >= judgedFrom)) return 'quiet'
  if (facts.ratio >= noisyFrom) return 'noisy'
  return facts.ratio <= rareUpTo ? 'rare' : 'steady'
}

/** Why a quiet column is quiet: only bot updates changed it, or only versions changed, else it didn't change here. */
function quietHint(stats: ColumnStats): string {
  if (stats.bots) return 'Changed only on bot updates here'
  return stats.versionOnly ? 'Only versions changed here (dependency or action bumps)' : "Didn't change here; may not suit this repository"
}
