// Constants of a page glide's gaps (glide-gaps.ts): where a block drawn at only one end of a view change goes at the
// other, between its neighbors.

/**
 * How far a block may overlap the one before it along a list's axis, CSS px, and the list still count as a stack (see
 * `placeGaps`): neighbors that share a border, or round to a pixel apart, still stack.
 */
export const gapStackSlackPx = 1.5

/**
 * How far past its box, across a list's axis, a block growing into its gap is drawn, CSS px: its window clips it only
 * along the axis, so an outline, a shadow or text running past its sides still shows.
 */
export const gapCrossOverflowPx = 4096
