// What the `status-glyphs` check measures: change status drawn as a text character where a change icon belongs.

/**
 * How a change's status is drawn wrong: as a character (`statusGlyphProblem`): a glyph before a status word, a sign
 * alone, a sign before what changed, or a tilde before a count; or as a change icon's filled, circled badge where it is a
 * mark (`filled-mark`), outside a status, where its bare glyph belongs.
 */
export type StatusGlyphProblem = 'before-word' | 'alone' | 'before-value' | 'count' | 'filled-mark'

/** A change status drawn as a text character where the kit's change icon belongs (probe call `statusGlyphs`). */
export interface StatusGlyph {
  /** The entity (or the element) drawing it, described. */
  element: string
  /** The text as drawn, with the word after a glyph drawn apart from it; for a `filled-mark`, the icon's name. */
  text: string
  problem: StatusGlyphProblem
}
