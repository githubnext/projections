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

/**
 * What the stage fits when it draws no composition, CSS px: its empty-state message, as tall as the kit's
 * `.empty-state` (its `min-height`), and narrower than any stage, so it is never scaled: a content-sized frame is given
 * the message's height.
 */
export const emptyStage = {width: 160, height: 300}

// geometry.ts

/** Space between two dependencies on a change line. */
export const pillGap = 10

// lifetime-mark.ts

/** How many blocks a lifetime's mark stacks. */
export const blockCount: Record<Lifetime, number> = {singleton: 1, scoped: 2, transient: 4, unknown: 1}
