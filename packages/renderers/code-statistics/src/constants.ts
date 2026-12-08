// Named sizes, thresholds, limits and timings of this package (docs/maintainers/linting.md#rules-of-our-own).

// centre.tsx

/** The longest count a donut's hole shows whole (`999,999`); a longer one shows compact (`1.2M`) at every size. */
export const longest = 7

// renderer.tsx

/** Rows drawn at once; the host's table presents the complete model. */
export const statisticsRowLimit = 24

// share-diff.tsx

/**
 * The narrowest slice the rings draw, in view-box units along a ring's inner edge: wide enough that a one-line
 * language's color shows inside its change's edge. Diff mode draws still rings, so no slice jumps to it mid-motion.
 */
export const sliver = 6
