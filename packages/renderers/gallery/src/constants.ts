// Named sizes, thresholds, limits and timings of this package (docs/maintainers/linting.md#rules-of-our-own).

// stage.tsx

/**
 * A gallery with at most this many scenarios runs every one's renderer, as does one in a content-sized frame; a larger
 * one in a frame that scrolls runs only those near the view.
 */
export const eagerScenarios = 12
/** How many nested renderers load at once; the rest wait their turn. */
export const concurrentLoads = 4
/** How long a nested renderer has, once ready, to draw its scenario before its card fails, in milliseconds. */
export const paintTimeoutMs = 10_000
/** How long hovering an animated comparison plays it from before to after, in milliseconds. */
export const playMs = 2400

// view.tsx

/** In a content-sized frame, how many scenario sets are drawn, and how many scenarios of each. */
export const contentSets = 2
export const contentScenarios = 12
/** Most characters of a changed description the diff shows on each side; its title has both whole. */
export const descriptionLimit = 120
