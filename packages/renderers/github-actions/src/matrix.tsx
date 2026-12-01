// A matrix: its run count and policy, what every run shares, then its runs as a grid (or grids), and any extra runs.
import {ChangePills, Icon, ValueChange} from '@githubnext/projections-renderer-kit/react'
import type {Axis, AxisValue, GridCell, MatrixView, Panel} from './grid.js'
import {pills, shownMark, type Frame} from './pills.js'
import {Spelled} from './text.js'

const plural = (count: number) => `${count} ${count === 1 ? 'run' : 'runs'}`
/** A mark as the attribute that colors it, with the kit's change tokens. */
const changeAttribute = (mark: string) => (mark !== 'unchanged' ? {'data-change': mark} : {})

function Header({value, frame, strength, axis}: {value: AxisValue; frame: Frame; strength: number; axis: Axis}) {
  return (
    <span className="gha-axis-value pk-region" {...changeAttribute(shownMark(value.mark, frame, strength))}>
      {axis.runner && <Icon name="host" className="gha-icon" />}
      <code className="gha-code pk-diff-text">{value.text}</code>
    </span>
  )
}

/** One run: what tells it apart, and its runner when no row or column says it; its whole name on hover. */
function Cell({cell, frame, strength}: {cell: GridCell | null; frame: Frame; strength: number}) {
  if (!cell) {
    return (
      <span className="gha-run gha-vacant" title="No run: this combination is excluded">
        <span className="sr-only">No run</span>
      </span>
    )
  }
  const words = cell.name !== undefined ? `${cell.name}${cell.wasName !== undefined ? ` (was ${cell.wasName})` : ''}` : cell.label
  return (
    <span className="gha-run pk-region" title={words} {...changeAttribute(shownMark(cell.mark, frame, strength))}>
      <span className="gha-run-label pk-diff-text">
        <Spelled text={cell.label} />
      </span>
      {cell.runner !== undefined && (
        <span className="gha-run-runner">
          <Icon name="host" className="gha-icon" />
          <Spelled text={cell.runner} />
        </span>
      )}
    </span>
  )
}

function Grid({
  panel,
  rows,
  columns,
  frame,
  strength,
}: {
  panel: Panel
  rows?: Axis | undefined
  columns?: Axis | undefined
  frame: Frame
  strength: number
}) {
  const values = new Map(rows?.values.map(value => [value.text, value]))
  return (
    <figure className="gha-panel pk-region" {...changeAttribute(shownMark(panel.mark, frame, strength))}>
      {panel.title.length > 0 && (
        <figcaption className="gha-panel-title">
          {panel.title.map(item => (
            <span key={item.key}>
              <span className="gha-muted">{item.key} </span>
              <code className="gha-code pk-diff-text">{item.value.text}</code>
            </span>
          ))}
        </figcaption>
      )}
      <table className="gha-grid">
        {columns && (
          <thead>
            <tr>
              {rows && (
                <th scope="col" className="gha-corner">
                  {rows.key} \ {columns.key}
                </th>
              )}
              {columns.values.map(value => (
                <th key={value.text} scope="col">
                  <Header value={value} frame={frame} strength={strength} axis={columns} />
                </th>
              ))}
            </tr>
          </thead>
        )}
        <tbody>
          {panel.rows.map(row => {
            const value = values.get(row.key)
            return (
              <tr key={row.key}>
                {rows && value && (
                  <th scope="row">
                    <Header value={value} frame={frame} strength={strength} axis={rows} />
                  </th>
                )}
                {row.cells.map(item => (
                  <td key={item.key}>
                    <Cell cell={item.cell} frame={frame} strength={strength} />
                  </td>
                ))}
              </tr>
            )
          })}
        </tbody>
      </table>
    </figure>
  )
}

/** A matrix: its run count and policy, what every run shares, then its runs as a grid (or grids), and any extra runs. */
export function Matrix({view, frame, strength, job}: {view: MatrixView; frame: Frame; strength: number; job: string}) {
  const policy = view.policy.length ? <ChangePills items={pills(view.policy, frame, strength, false)} label="Strategy" /> : null
  if (view.kind === 'unknown') {
    return (
      <section className="gha-matrix" aria-label={`${job} matrix`}>
        <p className="gha-matrix-head">
          <span>Matrix known only when it runs:</span> {policy}
        </p>
        <p className="gha-unknown">
          <Spelled text={view.expression} />
        </p>
      </section>
    )
  }
  if (view.kind === 'exceeds') {
    return (
      <section className="gha-matrix" aria-label={`${job} matrix`}>
        <p className="gha-matrix-head">
          <span>More than {view.limit} runs, not expanded</span> {policy}
        </p>
        <ChangePills items={pills(view.dimensions, frame, strength)} label="Dimensions" />
      </section>
    )
  }
  const {before, after} = view.count
  const count =
    before !== undefined && after !== undefined && before !== after && frame.side === 'diff' ? (
      <ValueChange layout="inline" before={plural(before)} after={plural(after)} />
    ) : (
      plural(after ?? before ?? 0)
    )
  const constants = view.constants.map(entry => ({
    ...entry,
    text: `${entry.key}: ${entry.text}`,
    ...(entry.was !== undefined ? {was: `${entry.key}: ${entry.was}`} : {}),
  }))
  return (
    <section className="gha-matrix" aria-label={`${job} matrix`}>
      <p className="gha-matrix-head">
        <span className="gha-count">{count}</span>
        {policy}
      </p>
      {constants.length > 0 && (
        <div className="gha-constants">
          <span className="gha-muted">Every run</span>
          <ChangePills items={pills(constants, frame, strength)} label="Every run" />
        </div>
      )}
      {view.panels.map(panel => (
        <Grid key={panel.key} panel={panel} rows={view.rows} columns={view.columns} frame={frame} strength={strength} />
      ))}
      {view.extra.length > 0 && (
        <div className="gha-extra">
          {view.panels.length > 0 && <span className="gha-muted">Added by include</span>}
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
