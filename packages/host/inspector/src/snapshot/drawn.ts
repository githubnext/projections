import type {DrawnSize} from '@githubnext/projections-renderer-sdk/protocol'

/**
 * How much the snapshot's picture draws, from what each shown pane's renderer reported (`drawn`): the largest pane's,
 * by the changes it draws and then its items, since a reader reads every pane and the largest bounds what they take
 * in. Undefined when any shown pane reported none, so a measure is never of part of the picture.
 */
export function snapshotDrawn(panes: readonly {drawn?: DrawnSize | undefined}[]): DrawnSize | undefined {
  let largest: DrawnSize | undefined
  for (const {drawn} of panes) {
    if (!drawn) return undefined
    if (!largest || drawn.changes > largest.changes || (drawn.changes === largest.changes && drawn.items > largest.items)) largest = drawn
  }
  return largest
}
