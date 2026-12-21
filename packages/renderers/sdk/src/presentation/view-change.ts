// A view change: the renderer moving its picture from one view of the same document to another, as when the host's scope
// switches between Changes and All. What a renderer marks so the kit, hosts and the renderer checks see it.

/**
 * The Web Animations `id` of a renderer's view change, on every animation the kit's page glide plays. The renderer
 * checks' `settle` waits for animations with it to finish, so a check measures a view once it has landed; give a view
 * change a renderer plays with the Web Animations API itself the same `id`.
 */
export const viewChangeAnimationId = 'projections-view-change'

/**
 * Marks the root of a subtree that moves itself across a view change, such as a canvas laid out by the renderer: the
 * kit's page glide carries the element only as far as the block it sits in moves, and leaves its own move, and what is
 * inside it, to the renderer. Spread `ownViewChange` onto it.
 */
export const ownViewChangeAttribute = 'data-projections-own-view-change'
/** Spread onto the root of a subtree that moves itself across a view change (`ownViewChangeAttribute`). */
export const ownViewChange = {[ownViewChangeAttribute]: ''} as const
