// How present a `DataTable` row, and a group's heading with it, is while the table moves between revisions.
import {tablePresentFrom} from '../constants.js'

/**
 * How present a table row is at a progress, 0 to 1: a row both revisions have, and every row in the diff, wholly; an
 * entering row as far as the transition has gone (`progress`), a leaving one as far as it has still to go. A row keeps
 * its slot whatever its presence, fading in or out with its step.
 */
export function rowPresence(row: {before?: unknown; after?: unknown}, progress: number, diff: boolean): number {
  if (diff || (row.before !== undefined && row.after !== undefined)) {
    return 1
  }
  return row.after === undefined ? 1 - progress : progress
}

/** Whether a row (or a group's heading) at a presence is absent: faded wholly out of the revision shown. */
export const absentAt = (presence: number) => presence <= tablePresentFrom

/**
 * How present a group's heading is: as present as its most present row, read one row at a time, so a group of any size
 * (an extraction holds up to 250,000 entities) is measured without spreading its rows into one call, and stopping at
 * the first wholly present row.
 */
export function groupPresence<R>(rows: readonly R[], presenceOf: (row: R) => number): number {
  let most = 0
  for (const row of rows) {
    most = Math.max(most, presenceOf(row))
    if (most >= 1) {
      break
    }
  }
  return most
}
