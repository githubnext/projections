import {isChanged} from '@githubnext/projections-renderer-kit'
import type {FrameColumn} from './frame.js'
import {pixelTolerance} from './constants.js'
import {presentsChange} from './drawn.js'

/**
 * Where a row sits in its card: first (under the header), last (on the card's bottom edge), and whether the row over it
 * is drawn changed (its own change, or a key role or marker it presents) and meets it (`under`).
 */
export interface RowPlace {
  first: boolean
  last: boolean
  under: boolean
}

/** Each row's place in its card, from the rows' tops. */
export function rowPlaces(columns: readonly FrameColumn[]): Map<string, RowPlace> {
  const sorted = columns.toSorted((a, b) => a.top - b.top)
  return new Map(
    sorted.map((row, index) => {
      const above = sorted[index - 1]
      const changed = !!above && (isChanged(above.change) || presentsChange(above))
      const under = changed && Math.abs(row.top - (above.top + above.height)) < pixelTolerance
      return [row.change.id, {first: index === 0, last: index === sorted.length - 1, under}]
    }),
  )
}

/** A row's place as attributes: the last row takes the card's inner corners (see styles.css). */
export function placeAttributes(place: RowPlace | undefined): Record<string, string> {
  return {...(place?.first ? {'data-first': ''} : {}), ...(place?.last ? {'data-last': ''} : {})}
}

/**
 * A changed row's ends as the kit's change run (`pk-region-run`, see diff.css): its top line is its own rule, so only
 * the first row draws its top edge outside it (over the header's line); every changed row draws its bottom edge over
 * the line under it (the next row's rule, or the card's edge). Under a changed row, the line above is that row's bottom
 * edge, which takes both its ends, so its sides start under it (`data-run-under`).
 */
export function runAttributes(place: RowPlace | undefined): Record<string, string> {
  return {...(place?.first ? {'data-run-start': ''} : {}), 'data-run-end': '', ...(place?.under ? {'data-run-under': ''} : {})}
}
