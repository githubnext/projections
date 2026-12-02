// A matrix job's runs as a grid: its dimensions as rows, columns and, beyond two, small multiples, with each run's
// evaluated name, and in a comparison the rows, columns and runs that appear or disappear.
import {entries, orderFor, type Entry, type JobData, type Mark, type Run, type Side} from './model.js'
import {allValues, combine, constants, index, policy, runnerKey, signature, telling, unknownOf, valueText} from './runs.js'
import {axes, gridRuns, type Pair} from './axes.js'

/** One run: what tells it apart beyond its place in the grid (nothing when its row and column say it all), its name and runner. */
export interface GridCell {
  key: string
  label: string
  /** The run's evaluated name, which may still hold an expression only the run can evaluate. */
  name?: string
  /** The runner it asks for, when that varies by run and no row or column already says it. */
  runner?: string
  mark: Mark
  /** Before's name, when the run's name changed. */
  wasName?: string
}

export interface AxisValue {
  text: string
  mark: Mark
}

export interface Axis {
  key: string
  values: AxisValue[]
  /** The job's `runs-on` is this dimension: its values are runners. */
  runner: boolean
}

export interface Panel {
  key: string
  title: {key: string; value: AxisValue}[]
  mark: Mark
  /** Rows of cells, each keyed by its column; `cell` is `null` where no run is (an `exclude`d combination). */
  rows: {key: string; cells: {key: string; cell: GridCell | null}[]}[]
}

export type MatrixView =
  | {
      kind: 'grid'
      rows?: Axis
      columns?: Axis
      panels: Panel[]
      /** Runs an `include` entry adds of its own, and every run of a matrix with nothing to lay out across. */
      extra: GridCell[]
      /** Values every run has the same: what the grid needn't repeat. */
      constants: Entry[]
      /** `fail-fast` off, `max-parallel`. */
      policy: Entry[]
      count: {before?: number; after?: number}
    }
  | {kind: 'unknown'; expression: string; policy: Entry[]}
  | {kind: 'exceeds'; limit: number; dimensions: Entry[]; policy: Entry[]}

/** Builds a run's cell from its two revisions, or `null` where the side shows none. */
function cells(pair: Pair, keys: readonly string[], order: readonly string[], placed: ReadonlySet<string>) {
  const {old, now, oldRuns, nowRuns, side, runner} = pair
  const oldTelling = telling(old, oldRuns, order),
    nowTelling = telling(now, nowRuns, order)
  const varied = (runs: readonly Run[]) => new Set(runs.map(item => item.runsOn?.join(', '))).size > 1
  const runnerShown = runner !== undefined && placed.has(runner)
  return (key: string, was: Run | undefined, is: Run | undefined, onGrid = true): GridCell | null => {
    const run = side === 'before' ? was : (is ?? (side === 'diff' ? was : undefined))
    if (!run) return null
    const mark: Mark = !was ? 'added' : !is ? 'removed' : signature(was, keys) === signature(is, keys) ? 'unchanged' : 'modified'
    const mine = run === is ? nowTelling : oldTelling
    // In the grid, the row, column and grid say the axes' values: a cell says only what else tells its run apart.
    const label = mine
      .filter(name => !onGrid || !keys.includes(name))
      .map(name => valueText(run.values[name]))
      .filter(text => text !== '' && text !== '—')
      .join(' · ')
    const runsOn = !runnerShown && varied(run === is ? nowRuns : oldRuns) ? run.runsOn : undefined
    return {
      key,
      label: label || (onGrid ? '' : 'run'),
      ...(run.name !== undefined ? {name: run.name} : {}),
      ...(runsOn ? {runner: runsOn.join(', ')} : {}),
      mark,
      ...(mark === 'modified' && was?.name !== undefined && was.name !== is?.name ? {wasName: was.name} : {}),
    }
  }
}

/** One grid per combination of the small multiples' values, each with a row per row value and a cell per column. */
function grids(
  pair: Pair,
  plan: ReturnType<typeof axes>,
  cellOf: ReturnType<typeof cells>,
): {rows?: Axis; columns?: Axis; panels: Panel[]} {
  const {keys, rowKey, columnKey, panelKeys, axisOf} = plan
  const placedKey = (run: Run) => keys.map(key => `${key}=${valueText(run.values[key])}`).join('\u0000')
  const oldGrid = index(gridRuns(pair.oldRuns), placedKey),
    nowGrid = index(gridRuns(pair.nowRuns), placedKey)
  const rows = rowKey !== undefined ? axisOf(rowKey) : undefined
  const columns = columnKey !== undefined ? axisOf(columnKey) : undefined
  const combos = panelKeys
    .map(axisOf)
    .reduce<{key: string; value: AxisValue}[][]>(
      (out, axis) => out.flatMap(prefix => axis.values.map(value => [...prefix, {key: axis.key, value}])),
      [[]],
    )
  const lines = <T>(axis: Axis | undefined, fallback: T) => axis?.values ?? [fallback]
  const drawn = combos.flatMap((title): Panel[] => {
    const at = (row: AxisValue | undefined, column: AxisValue | undefined) => {
      const values = new Map(title.map(item => [item.key, item.value.text]))
      if (rowKey !== undefined && row) values.set(rowKey, row.text)
      if (columnKey !== undefined && column) values.set(columnKey, column.text)
      return keys.map(name => `${name}=${values.get(name) ?? '—'}`).join('\u0000')
    }
    const grid = lines(rows, undefined).map(row => ({
      key: row?.text ?? '',
      cells: lines(columns, undefined).map(column => {
        const key = at(row, column)
        return {key: column?.text ?? '', cell: cellOf(key, oldGrid.get(key), nowGrid.get(key))}
      }),
    }))
    if (grid.every(row => row.cells.every(item => item.cell === null))) return []
    const key = title.map(item => `${item.key}=${item.value.text}`).join('\u0000')
    return [{key, title, mark: combine(title.map(item => item.value.mark)), rows: grid}]
  })
  return {...(rows ? {rows} : {}), ...(columns ? {columns} : {}), panels: drawn}
}

/**
 * A matrix job's grid, for one revision or both. Dimensions that vary are the axes; a dimension with one value, and
 * anything else every run has alike, is a constant. In a comparison the axes take both revisions' values, so a value only
 * one has is a row, column or grid appearing or disappearing, and each run is matched by its place: added, removed, or
 * modified when its name, runner or other values changed. Expressions only a run can evaluate stay as written.
 */
export function matrixView(before: JobData, after: JobData, side: Side): MatrixView | undefined {
  const shownJob = side === 'before' ? before : after
  const shown = shownJob.matrix
  if (!shown) return undefined
  const policies = entries(policy(before.matrix), policy(after.matrix), side)
  const expression = unknownOf(shown)
  if (expression !== undefined) return {kind: 'unknown', expression, policy: policies}
  if (shown.exceeds !== undefined || !shown.runs) {
    const dimensions = shown.dimensions.map(item => ({
      key: item.key,
      text: `${item.key} × ${item.values?.length ?? 0}`,
      mark: 'unchanged' as const,
    }))
    return {kind: 'exceeds', limit: shown.exceeds ?? 256, dimensions, policy: policies}
  }
  // Both revisions compare only when both expand; otherwise the shown one stands alone, unmarked.
  const other = side === 'before' ? after.matrix : before.matrix
  const comparable = other?.runs !== undefined && unknownOf(other) === undefined
  const old = comparable && side !== 'before' ? other : shown
  const now = comparable && side === 'before' ? other : shown
  const pair: Pair = {old, now, oldRuns: old.runs ?? [], nowRuns: now.runs ?? [], side, runner: runnerKey(shownJob)}
  const plan = axes(pair)
  const order = [plan.rowKey, plan.columnKey, ...plan.panelKeys].filter(key => key !== undefined)
  const cellOf = cells(pair, plan.keys, order, new Set(order.slice(0, 2)))
  // With nothing to lay out across, every run is listed.
  const gridded = plan.keys.length > 0
  const grid = gridded ? grids(pair, plan, cellOf) : {panels: []}
  const listed = (runs: readonly Run[]) => index(gridded ? runs.filter(run => run.added) : runs, allValues)
  const oldExtra = listed(pair.oldRuns),
    nowExtra = listed(pair.nowRuns)
  const extra = orderFor([...oldExtra.keys()], [...nowExtra.keys()], side).flatMap(key => {
    const cell = cellOf(key, oldExtra.get(key), nowExtra.get(key), false)
    return cell ? [cell] : []
  })
  const fixed = (runs: readonly Run[]) => constants(runs).filter(item => !plan.keys.includes(item.key))
  // A value every run now shares that some run had before isn't new: only one no run had is.
  const shared = (mine: readonly {key: string; text: string}[], theirs: readonly {key: string; text: string}[], runs: readonly Run[]) => [
    ...mine,
    ...theirs.filter(item => !mine.some(own => own.key === item.key) && runs.some(run => valueText(run.values[item.key]) === item.text)),
  ]
  const oldFixed = fixed(pair.oldRuns),
    nowFixed = fixed(pair.nowRuns)
  return {
    kind: 'grid',
    ...grid,
    extra,
    constants:
      side === 'diff'
        ? entries(shared(oldFixed, nowFixed, pair.oldRuns), shared(nowFixed, oldFixed, pair.nowRuns), side)
        : entries(oldFixed, nowFixed, side),
    policy: policies,
    count:
      side === 'diff' && comparable
        ? {before: pair.oldRuns.length, after: pair.nowRuns.length}
        : {after: (side === 'before' ? pair.oldRuns : pair.nowRuns).length},
  }
}
