/** The phone width the layout spec draws at, as the renderer checks' phone frame does. */
export const PHONE_WIDTH = 390

/** The narrow widths no card's text may overflow at: a phone's, and narrower. */
export const NARROW_WIDTHS = [PHONE_WIDTH, 320, 280]

/** How far, in CSS pixels, a glyph's box may pass its holder's edge for rounding before it counts as overflowing. */
export const TEXT_SLACK = 0.5

/** The scenario with no records, which draws no facts to measure. */
export const NO_RECORDS_SCENARIO = 'empty'

/**
 * Each scenario's changed records, by ID, and the words their footers say. A status change alone says the status the
 * record moved to; one with other edits as well adds Modified; an edit without one says Modified.
 */
export const FOOTER_WORDS: Record<string, Record<string, string[]>> = {
  supersede: {'0002': ['Superseded']},
  'superseded-and-edited': {'0002': ['Superseded', 'Modified'], '0003': ['Modified']},
  accepted: {'0003': ['Accepted'], '0001': ['Accepted', 'Modified']},
  rewritten: {'0003': ['Proposed again'], '0001': ['Proposed again', 'Modified']},
}
