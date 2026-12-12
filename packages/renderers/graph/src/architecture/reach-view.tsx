// The architecture's reach view: what each entry point reaches, as a grid per kind of entry point, rows the entry
// points and columns the outside systems their flows reach. A comparison lists the entry points whose reach changed
// and folds the rest.
import {useEffect, useMemo, useState} from 'react'
import type {RendererControl} from '@githubnext/projections-renderer-sdk/protocol'
import {
  ContentView,
  Fold,
  Group,
  MatrixGrid,
  Stack,
  useKindNoun,
  type MatrixAxis,
  type MatrixCell,
  type RendererProps,
} from '@githubnext/projections-renderer-kit/react'
import {countText} from '@githubnext/projections-renderer-kit'
import {reachRowLimit} from '../constants.js'
import {comparisonSide} from '@githubnext/projections-renderer-sdk/crossover'
import {reachOnSide, reachTable, type ReachRow, type ReachTable} from './reach.js'

/** Draws `table` (`reachTable` of the document), declaring `controls` (the presentation's, which switch back). */
export function ReachView({
  props,
  table: whole,
  controls,
}: {
  props: RendererProps
  table: ReachTable
  controls: readonly RendererControl[]
}) {
  const {comparing, locale, onSelect, selectedId, declareControls} = props
  useEffect(() => declareControls(controls), [declareControls, controls])
  // A pane, or a moment of the transition, draws its own revision; the diff draws both.
  const side = comparisonSide({comparing, diff: props.diff, progress: props.progress})
  const table = useMemo(() => reachOnSide(whole, side), [whole, side])
  const noun = useKindNoun()
  const [open, setOpen] = useState<ReadonlySet<string>>(() => new Set())
  const columns: MatrixAxis = useMemo(
    () => ({name: 'reaches', values: table.columns.map(column => ({key: column.key, label: column.label, change: column.change}))}),
    [table],
  )
  return (
    <ContentView>
      <Stack>
        {table.groups.map(([kind, rows]) => {
          const words = noun(kind)
          const opened = open.has(kind)
          const toggle = () => setOpen(toggled(open, kind))
          // A comparison draws the entry points whose reach changed and folds the rest; one revision, the first
          // `reachRowLimit` of them. Either opens whole.
          const changed = rows.filter(row => row.changed)
          const first = comparing ? changed : rows.slice(0, reachRowLimit)
          const shown = opened ? rows : first
          const rest = rows.length - first.length
          return (
            <Group key={kind} title={words.plural} meta={countText(rows.length, words.singular, words.plural, locale)}>
              {shown.length > 0 && (
                <MatrixGrid
                  label={`What each of the ${words.plural} reaches`}
                  rows={{
                    name: words.singular,
                    font: 'code',
                    values: shown.map(row => ({key: row.id, id: row.id, label: row.label, change: row.change})),
                  }}
                  columns={columns}
                  cell={(key, column) => cellOf(shown, key, column, side)}
                  emphasis={props.highlighting}
                  onSelect={onSelect}
                  selectedId={selectedId}
                />
              )}
              {rest > 0 && (
                <Fold
                  count={rest}
                  noun={words.plural}
                  // One revision's rest isn't unchanged: it is more of the same.
                  label={comparing ? undefined : countText(rest, `more ${words.singular}`, `more ${words.plural}`, locale)}
                  open={opened}
                  onToggle={toggle}
                />
              )}
            </Group>
          )
        })}
      </Stack>
    </ContentView>
  )
}

/**
 * A cell: a mark where the entry point calls the system, the word where it writes to it, as the revision drawn says
 * (the diff, After's unless it left). `metadata.reaches` doesn't say, so its cells are marks.
 */
function cellOf(rows: readonly ReachRow[], key: string, column: string | undefined, side: 'diff' | 'before' | 'after'): MatrixCell | null {
  const row = rows.find(entry => entry.id === key)
  const cell = column === undefined ? undefined : row?.cells.get(column)
  if (!row || !cell || column === undefined) return null
  const writes = side === 'before' ? cell.writes.before : (cell.writes.after ?? cell.writes.before)
  return {
    change: cell.change,
    title: `${row.label} ${writes === true ? 'writes to' : 'reaches'} ${column}`,
    ...(writes === true ? {content: <span className="pk-label">writes</span>} : {}),
    ...(cell.id === undefined ? {} : {id: cell.id}),
  }
}

function toggled(set: ReadonlySet<string>, key: string): ReadonlySet<string> {
  const next = new Set(set)
  if (next.has(key)) next.delete(key)
  else next.add(key)
  return next
}

/** The reach table of a document, or undefined when it says nothing of reach (see `reachTable`). */
export function useReachTable(model: RendererProps['model']): ReachTable | undefined {
  return useMemo(() => reachTable(model), [model])
}
