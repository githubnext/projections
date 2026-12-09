// What a picture draws, as a renderer reports it to its host (the renderer message `drawn`, `DrawnSize`): the cards,
// rows, groups and bands it lays out after its folds and the Changes scope, and how many of them are drawn as changes.
// Hosts and tools judge whether a picture can be read by it (`projections adopt` bookmarks no change whose picture
// draws too many changes), not by how many items the comparison holds.
import type {ChangeStatus} from '@githubnext/projections-schemas'
import type {DrawnSize} from '@githubnext/projections-renderer-sdk/protocol'
import {isChanged, type ChangeClassification} from './emphasis.js'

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

/** A drawn relationship between two drawn items, by their IDs, with its change. */
export interface DrawnLink extends DrawnRow {
  /** The ID of the drawn item the relationship starts at. */
  fromId: string
  /** The ID of the drawn item the relationship ends at. */
  toId: string
}

/**
 * The items a changed relationship starts or ends at. Relationships aren't counted among what a picture draws (they are
 * read with what they join), so the items they join carry their change: a reader reads a rewired dependency, or a
 * requirement that moved, at the cards it joins. A picture that only rewires its items still draws changes.
 */
export function changedEnds(links: Iterable<DrawnLink>): ReadonlySet<string> {
  const ends = new Set<string>()
  for (const link of links) {
    if (!isChanged(link)) continue
    ends.add(link.fromId)
    ends.add(link.toId)
  }
  return ends
}

/**
 * What one thing a person reads on its own (a card, a row, a fold) draws: one item, a change when `changed`; while it
 * isn't `drawn` (a card a closed fold hides, one wholly faded out), nothing (`nothingDrawn`), rather than no size at all,
 * so a picture whose every item is hidden still says what it draws.
 */
export function drawnItem(changed: boolean, drawn = true): DrawnSize {
  return drawn ? {items: 1, changes: changed ? 1 : 0} : nothingDrawn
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

/** A change as a kit primitive is given it: a row's change, or a classification (`changeMark`'s). */
export type DrawnChange = {status: ChangeStatus; renamed?: boolean | undefined} | ChangeClassification

/**
 * Whether a kit primitive (a card, row, group or fold) is drawn as a change, for what the picture draws (`drawnSize`):
 * when its change or its diff mark is anything but unchanged, or it presents changes drawn inside it (`holdsChanges`).
 */
export function drawsChange(change: DrawnChange | undefined, mark?: DrawnChange, holdsChanges = false): boolean {
  const changed = (value: DrawnChange | undefined) =>
    value !== undefined && (typeof value === 'string' ? value !== 'unchanged' : isChanged(value))
  return holdsChanges || changed(change) || changed(mark)
}
