// What a change of scope draws leaving (react/scope-ghosts.ts).

/**
 * At most how many blocks a change of scope draws leaving (`drawGhosts`): past it, the rest go at once, so a page that
 * drops thousands of rows doesn't copy them all.
 */
export const glideGhostLimit = 400
/** Marks the layer a change of scope draws what leaves in: not a block of the page, so no later glide moves or copies it. */
export const glideGhostAttribute = 'data-projections-glide-ghosts'
