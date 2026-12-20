// Named sizes, thresholds, limits and timings of this package (docs/maintainers/linting.md#rules-of-our-own).

// folding.ts

/** Unchanged lines kept around each change; longer unchanged runs fold into a gap. */
export const contextLines = 3

// model.ts

/** Rows rendered per output; longer texts show a notice. */
export const lineLimit = 2000

// rows.ts

/** Longest line, in characters, whose words are compared. */
export const wordLimit = 1000
/** The most of a line that may change for its words to be marked; past it, the line reads as replaced whole. */
export const markedWordShare = 0.6

// view.tsx

/** Below this width two columns read as one: the diff shows as one column. */
export const narrowWidth = 640
