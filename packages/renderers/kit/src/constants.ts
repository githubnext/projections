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
