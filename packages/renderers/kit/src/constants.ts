// The kit's sizes, thresholds and limits, each named and documented once (docs/maintainers/linting.md#rules-of-our-own).

/**
 * The least share of a passage's word characters a word diff must keep for `proseDiff` to draw it as runs: below it,
 * most of the passage changed, and interleaved fragments read worse than the old passage struck through and the new
 * one after it. Measured against the shorter of the two passages (`isRewrite`).
 */
export const proseKeptShare = 0.45

/**
 * How alike a removed and an added list item must read for `listDiff` to pair them as one reworded item: the share of
 * the shorter item's word characters a word diff of the two keeps (`itemLikeness`).
 */
export const listPairedShare = 0.5

/**
 * The most items either list may have for `listDiff` to align them item by item; past it, the lists are compared as
 * wholes (every item that differs removed or added), since alignment takes time in the product of their lengths.
 */
export const listDiffMaxItems = 1000

/**
 * The most tokens (words, spaces, punctuation) either passage may have for `proseDiff` to align them word by word, as
 * the SDK's `wordDiff` allows; a longer passage is drawn as a rewrite.
 */
export const proseDiffMaxTokens = 2000

/**
 * The most removed and added items `listDiff` compares for rewording (`pairRewords`), each comparison a word diff: past
 * it, the items left are drawn removed and added, so two long unrelated lists never take seconds to draw.
 */
export const listPairComparisons = 4000

/**
 * How much crossing work one routing pass spends polishing its routes, in samples walked (`crossingWork.walked`: both
 * routes' samples for each pair whose bounds meet): a corridor between cards, tracks ordered to cross least,
 * converging routes untangled, trunks swapped and hidden lines moved off. Each weighs a route against the others it
 * may cross, so around hubs hundreds of long routes share (a module every example calls, a variable every resource
 * reads) the work grows with the square of their routes, and a graph of thousands of relationships took minutes.
 * Past it, the routes not yet built take one S where it is clear and ELK's course elsewhere, runs sharing a gap still
 * take tracks of their own in the rule's order, and the gap still grows for them: every route is drawn, with less
 * polish. The heaviest graphs the kit lays out in full (a monorepo's 592 imports, a hub-heavy module graph) walk at
 * most about half of it.
 */
export const routePolishSamples = 300_000_000

/** Sample spacing, in layout units, of the routes `separateBundles` counts crossings of. */
export const bundleSampleSpacing = 8

/** How near, in layout units, a crossing of bundled routes may come to a point they share before it counts. */
export const bundleCrossingRadius = 6

/** The cell, in layout units, crossings of bundled routes are counted in: crossings this close are one place. */
export const bundleCrossingCell = 4

/** How many crossings elsewhere one crossing of routes into or out of one card outweighs when bundles are ordered. */
export const convergingCrossingWeight = 1000
