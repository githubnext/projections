// What a schema's picture draws (the renderer message `drawn`, the kit's `drawnSize`): every table card, each row in it
// (a column, key or enum value, or a fold standing for many), and every tag, that the frame shows.
import {drawnSize} from '@githubnext/projections-renderer-kit'
import type {DrawnSize} from '@githubnext/projections-renderer-sdk/protocol'
import type {SchemaFrame} from './frame.js'
import {tagLimit} from './tags.js'

/**
 * What `frame` draws: its present cards, rows and tags (at most `tagLimit`, as the tag list draws them), each a change
 * when its own change is one.
 */
export function schemaDrawn(frame: SchemaFrame): DrawnSize {
  const present = <T extends {opacity: number}>(items: readonly T[]) => items.filter(item => item.opacity > 0)
  const drawn = [...present(frame.tables.flatMap(table => [table, ...table.columns])), ...present(frame.tags).slice(0, tagLimit)]
  return drawnSize(drawn.map(({change}) => ({id: change.id, status: change.status, renamed: change.renamed})))
}
