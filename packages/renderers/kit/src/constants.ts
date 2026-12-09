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

/** The least presence (`rowPresence`) a table row or a group's heading is drawn at; at or below it, it is absent. */
export const tablePresentFrom = 0.01
