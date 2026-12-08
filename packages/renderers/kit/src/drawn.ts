// What a picture draws, as a renderer reports it to its host (the renderer message `drawn`, `DrawnSize`): the cards,
// rows, groups and bands it lays out after its folds and the Changes scope, and how many of them are drawn as changes.
// Hosts and tools judge whether a picture can be read by it (`projections adopt` bookmarks no change whose picture
// draws too many changes), not by how many items the comparison holds.
import type {ChangeStatus} from '@githubnext/projections-schemas'
import type {DrawnSize} from '@githubnext/projections-renderer-sdk/protocol'
import {isChanged} from './emphasis.js'

/** One thing a picture lays out to be read on its own: a card, row, group or band, with its change. */
export interface DrawnRow {
  /** What the row draws, as its card's or row's ID: a row drawn twice counts once. */
  id: string
  /** Its change: anything but `unchanged` draws it as a change. */
  status: ChangeStatus
  /** Whether it was renamed, which draws it as a change too. */
  renamed?: boolean | undefined
}

/** A picture that draws nothing. */
export const nothingDrawn: DrawnSize = {items: 0, changes: 0}

/**
 * The size of a picture that lays out `rows`: each row once (by ID), a fold or summary card counting as one however
 * many items it stands for. A row is drawn as a change when it is changed or renamed (`isChanged`), or when
 * `holdsChanges` says it presents changes folded into it (an unchanged card that says `3 changes below`).
 */
export function drawnSize(rows: Iterable<DrawnRow>, holdsChanges?: (id: string) => boolean): DrawnSize {
  const items = new Set<string>()
  const changes = new Set<string>()
  for (const row of rows) {
    items.add(row.id)
    if (isChanged(row) || holdsChanges?.(row.id)) changes.add(row.id)
  }
  return {items: items.size, changes: changes.size}
}

/** One picture's size from the sizes of its parts, such as canvases drawn one after another in a pane. */
export function totalDrawn(parts: Iterable<DrawnSize>): DrawnSize {
  let total = nothingDrawn
  for (const part of parts) {
    total = {
      items: total.items + part.items,
      changes: total.changes + part.changes,
    }
  }
  return total
}
