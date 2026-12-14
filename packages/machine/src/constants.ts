// The machine package's limits, named once and grouped by the module that uses them.

// testing.ts

/** The longest path `explore` follows by default (`ExploreOptions.depth`). */
export const exploreDepth = 12
/** The most distinct states `explore` visits by default (`ExploreOptions.limit`) before it stops and reports `truncated`. */
export const exploreLimit = 20_000
