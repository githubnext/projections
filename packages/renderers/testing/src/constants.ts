// The testing package's sizes, named once.

/**
 * The frames `stage-overflow` measures, CSS px: a desktop window (Playwright's Desktop Chrome) and the renderer gallery's
 * stage beside its list of examples and its notes at a 1440px window.
 */
export const stageOverflowWidths: readonly number[] = [1280, 748]
/** How many characters of a value a report shows before the separator it is about (`…References|,`). */
export const separatorContext = 12
/** CSS px a box's content may run past its width, from rounding, before the box counts as cutting it short. */
export const overflowSlack = 0.5

/** Milliseconds in a second, for saying a wait in seconds. */
export const MS_PER_SECOND = 1000

// measure/covered.ts

/** Most covered texts `coveredText` reports: enough to show the pattern, few enough to read. */
export const coveredReported = 10
/** How much of a covered text a report quotes, in characters. */
export const coveredQuoted = 40
