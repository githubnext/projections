// What the text checks measure: breaks, cuts, kind lines, names off their value's line and subject icons out of place.

/** A line break inside a word (probe call `textBreaks`). */
export interface WordBreak {
  /** The entity (or element) holding the text, described. */
  element: string
  /** The text either side of the break, the break marked `|`. */
  text: string
  /** A separator on its value's last line but this many CSS pixels from its last character, rather than below it. */
  apart?: number
}

/** Text cut short with an ellipsis where it had room to wrap (probe call `textCuts`). */
export interface TextCut {
  /** The entity (or element) holding the text, described. */
  element: string
  /** The text as drawn, its ellipsis included. */
  text: string
  /** How many lines the text takes: 1 for a box cut on one line, else its wrapped lines. */
  lines: number
  /** Whether the text is part of a changed value (`data-projections-changed-value`), whose cut may hide the change. */
  changed?: true
}

/** A name drawn beside its value but off the value's first line (probe call `labelLines`). */
export interface LabelLine {
  /** The entity (or element) holding the name, described. */
  element: string
  /** The name and the start of its value, as drawn. */
  label: string
  value: string
  /** How far the middle of the value's first character is below the name's (negative: above), in CSS px. */
  offset: number
}

/** A kind label cut at its start, or cut while its note shows (probe call `kindLines`). */
export interface KindLineCut {
  /** The entity holding the kind label, described. */
  element: string
  /** The kind label as drawn. */
  kind: string
  /** Where it is cut wrongly: at its start, or at its end while its note (`note`) still shows. */
  cut: 'start' | 'before-note'
  note?: string
}

/** A subject icon out of its place (probe call `subjectIcons`). */
export interface SubjectIconPlacement {
  /** The entity (or the line) holding the icon, described. */
  element: string
  /** The icon's name, a subject in the SDK's `subjectIconNames`. */
  icon: string
  /**
   * What is wrong: `exposed` to assistive technology (it isn't `aria-hidden`), `wordless` (no word on its line), or in
   * a `row`, cell, chip, value or status rather than before a section's title or a card's kind word.
   */
  problem: 'exposed' | 'wordless' | 'row'
}
