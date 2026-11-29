import type {FrameColumn} from './frame.js'

/** Where a row sits in its card: first (under the header) or last (on the card's bottom edge). */
export interface RowPlace {
  first: boolean
  last: boolean
}

/** Each row's place in its card, from the rows' tops. */
export function rowPlaces(columns: readonly FrameColumn[]): Map<string, RowPlace> {
  const sorted = columns.toSorted((a, b) => a.top - b.top)
  return new Map(sorted.map((row, index) => [row.change.id, {first: index === 0, last: index === sorted.length - 1}]))
}

/** A row's place as attributes: the last row takes the card's inner corners (see styles.css). */
export function placeAttributes(place: RowPlace | undefined): Record<string, string> {
  return {...(place?.first ? {'data-first': ''} : {}), ...(place?.last ? {'data-last': ''} : {})}
}

/**
 * A changed row's ends as the kit's change run (`pk-region-run`, see diff.css): its top line is its own rule, so only
 * the first row draws its top edge outside it (over the header's line); every changed row draws its bottom edge over
 * the line under it (the next row's rule, or the card's edge).
 */
export function runAttributes(place: RowPlace | undefined): Record<string, string> {
  return {...(place?.first ? {'data-run-start': ''} : {}), 'data-run-end': ''}
}
