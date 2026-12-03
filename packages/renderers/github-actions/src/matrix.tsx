// A matrix: its runs as a grid (or grids) on the kit's `MatrixGrid`, each heading once and each run a mark or only what
// its row and column don't say, then any runs `include` adds on their own. Dimension names are words; values are code.
import {identifier} from '@githubnext/projections-renderer-sdk/presentation'
import {MatrixGrid, type MatrixAxis, type MatrixCell} from '@githubnext/projections-renderer-kit/react'
import type {Axis, GridCell, MatrixView, Panel} from './grid.js'
import {shownMark, spoken, type Frame} from './values.js'
import {Spelled} from './text.js'

/** A mark as the attribute that colors it, with the kit's change tokens. */
const changeAttribute = (mark: string) => (mark !== 'unchanged' ? {'data-change': mark} : {})

/** A run's whole name: its evaluated name (and Before's, when it changed), else what tells it apart. */
const runName = (cell: GridCell) =>
  cell.name !== undefined ? `${cell.name}${cell.wasName !== undefined ? ` (was ${cell.wasName})` : ''}` : cell.label

/** What a run shows beyond its row and column: its own values and the runner it asks for, if any. */
function own(cell: GridCell) {
  if (!cell.label && cell.runner === undefined) return undefined
  return (
    <span className="gha-run-own">
      {cell.label && (
        <span {...identifier} className="gha-run-label pk-label pk-diff-text">
          <Spelled text={cell.label} />
        </span>
      )}
      {cell.runner !== undefined && (
        <span {...identifier} className="gha-run-runner pk-label">
          <Spelled text={cell.runner} />
        </span>
      )}
    </span>
  )
}

/** One run as a matrix cell: a mark, or what tells it apart, with its whole name for a pointer and screen readers. */
function cellOf(cell: GridCell | null, frame: Frame, strength: number): MatrixCell | null {
  if (!cell) return null
  const content = own(cell)
  return {change: shownMark(cell.mark, frame, strength), title: runName(cell) || 'run', ...(content ? {content} : {})}
}

/** A run `include` adds of its own: what tells it apart, in a quiet cell, its whole name on hover. */
function Cell({cell, frame, strength}: {cell: GridCell; frame: Frame; strength: number}) {
  const shown = shownMark(cell.mark, frame, strength)
  return (
    <span className="gha-run pk-region" title={runName(cell)} {...changeAttribute(shown)}>
      {own(cell)}
      <span className="sr-only">
        {spoken(shown)}
        {runName(cell) || 'run'}
      </span>
    </span>
  )
}

const axisOf = (axis: Axis, frame: Frame, strength: number): MatrixAxis => ({
  name: axis.key,
  code: true,
  values: axis.values.map(value => ({key: value.text, change: shownMark(value.mark, frame, strength)})),
})

function Grid({
  panel,
  rows,
  columns,
  frame,
  strength,
  job,
}: {
  panel: Panel
  rows?: Axis | undefined
  columns?: Axis | undefined
  frame: Frame
  strength: number
  job: string
}) {
  // A lone dimension lies as the axes put it: across, in one row under its values, unless it's the runner, whose long
  // labels go down the side.
  const side = rows ?? columns
  if (!side) return null
  const across = rows ? columns : undefined
  const cells = new Map(panel.rows.map(row => [row.key, new Map(row.cells.map(item => [item.key, item.cell]))]))
  // With one dimension, a row holds one run: its row's only cell.
  const find = (row: string, column: string | undefined) => {
    const line = rows ? cells.get(row) : cells.get(panel.rows[0]?.key ?? '')
    if (!line) return null
    if (!rows) return line.get(row) ?? null
    return column === undefined ? ([...line.values()][0] ?? null) : (line.get(column) ?? null)
  }
  const shown = shownMark(panel.mark, frame, strength)
  const caption =
    panel.title.length > 0 ? (
      <span className="gha-panel-title pk-region" {...changeAttribute(shown)}>
        {shown !== 'unchanged' && <span className="sr-only">{spoken(shown)}</span>}
        {panel.title.map(item => (
          <span key={item.key}>
            <span className="pk-type-label">{item.key}</span>{' '}
            <code {...identifier} className="gha-code pk-diff-text">
              {item.value.text}
            </code>
          </span>
        ))}
      </span>
    ) : undefined
  return (
    <MatrixGrid
      label={`${job} runs`}
      rows={axisOf(side, frame, strength)}
      {...(across ? {columns: axisOf(across, frame, strength)} : {})}
      across={!rows}
      cell={(row, column) => cellOf(find(row, column), frame, strength)}
      vacant="No run: this combination is excluded"
      {...(caption ? {caption} : {})}
    />
  )
}

/** A matrix's runs: a grid (or one per combination of its further dimensions), then any runs `include` adds alone. */
export function Runs({
  view,
  frame,
  strength,
  job,
}: {
  view: Extract<MatrixView, {kind: 'grid'}>
  frame: Frame
  strength: number
  job: string
}) {
  if (!view.panels.length && !view.extra.length) return null
  return (
    <section className="gha-matrix" aria-label={`${job} runs`}>
      {view.panels.map(panel => (
        <Grid key={panel.key} panel={panel} rows={view.rows} columns={view.columns} frame={frame} strength={strength} job={job} />
      ))}
      {view.extra.length > 0 && (
        <div className="gha-extra">
          {view.panels.length > 0 && <span className="pk-type-label">Added by include</span>}
          <ul className="gha-runs">
            {view.extra.map(cell => (
              <li key={cell.key}>
                <Cell cell={cell} frame={frame} strength={strength} />
              </li>
            ))}
          </ul>
        </div>
      )}
    </section>
  )
}
