// The dependency-injection renderer's sizes, thresholds and limits, each named and documented in one place.

import type {Lifetime} from './model.js'

/**
 * Cards a composition draws at most, of both revisions together (`diCap`). Only these are laid out, routed and measured,
 * so a container of thousands of registrations costs what this many cards cost; the host's table presents the complete
 * model.
 */
export const diUnitLimit = 400

// card.tsx

/** Space between the frame and a fitted composition, CSS px. */
export const diPadding = 16

// geometry.ts

/** Space between two dependencies on a change line. */
export const pillGap = 10

// flow.ts, diff-text.ts

/**
 * Float rounding when counting the characters a width holds: a width of exactly n advances, give or take rounding,
 * holds n.
 */
export const fitRounding = 1e-9

// lifetime-mark.ts

/** How many blocks a lifetime's mark stacks. */
export const blockCount: Record<Lifetime, number> = {singleton: 1, scoped: 2, transient: 4, unknown: 1}

// transition.ts

/** How near 0 or 1 a crossfade's progress counts as settled at that end, so rounding never leaves a unit a hair short of it. */
export const endSnap = 1e-9
