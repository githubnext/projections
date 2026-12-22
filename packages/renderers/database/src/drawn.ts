// What a schema's picture draws (the renderer message `drawn`, the kit's `drawnSize`): every table card, each row in it
// (a column, key or enum value, or a fold standing for many), and every tag the tag list has a place for, that the
// frame shows.
import {changedEnds, drawnSize, isChanged, type DrawnRow} from '@githubnext/projections-renderer-kit'
import type {DrawnSize} from '@githubnext/projections-renderer-sdk/protocol'
import type {FrameColumn, SchemaFrame} from './frame.js'

/** What a frame draws that a person can see: anything not wholly faded out. */
const present = <T extends {opacity: number}>(items: readonly T[]) => items.filter(item => item.opacity > 0)

/**
 * Whether a column row reads as changed through a change it presents rather than its own: a key role it gains or loses
 * (`roleSource`), or a changed constraint its key marker stands for.
 */
export function presentsChange(column: FrameColumn): boolean {
  return column.roleSource !== undefined || (column.marker?.change !== undefined && isChanged(column.marker.change))
}

/**
 * What `frame` draws: its present cards and rows, and the present tags among `admittedTags` (`admittedTagIds`, those the
 * tag list has a place for). Each is a change when its own change is one, when it presents one (`presentsChange`), or
 * when a present changed link starts or ends at its card (the kit's `changedEnds`): a foreign key that only moves, or a
 * new many-to-many link, is read at the tables it joins.
 */
export function schemaDrawn(frame: SchemaFrame, admittedTags: ReadonlySet<string>): DrawnSize {
  const row = ({change}: {change: FrameColumn['change']}): DrawnRow => ({id: change.id, status: change.status, renamed: change.renamed})
  const columns = present(frame.tables.flatMap(table => table.columns))
  const tags = present(frame.tags).filter(tag => admittedTags.has(tag.change.id))
  const ends = changedEnds(
    present(frame.links).map(link => ({id: link.key, status: link.status, fromId: link.dependent, toId: link.principal})),
  )
  const presenting = new Set(columns.filter(presentsChange).map(column => column.change.id))
  const rows = [...present(frame.tables), ...columns, ...tags].map(row)
  return drawnSize(rows, id => ends.has(id) || presenting.has(id))
}
