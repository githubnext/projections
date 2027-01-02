// How a page glide draws what arrives or leaves while what moves passes over it (glide-cover.ts).

/**
 * How far a moving block may share with one that arrives or leaves, CSS px, down or across, before it passes over it:
 * touching edges don't.
 */
export const glideCoverSlackPx = 1
/**
 * How far past either side a block that arrives or leaves is still drawn while what moves past it hides part of it, as
 * a share of its width: what it draws beyond its box across (a halo, a long name) isn't cut.
 */
export const glideCoverOutsideShare = 1
/**
 * How many keyframes a clip that keeps what arrives or leaves out from under what moves is written as between each two of
 * the glide's own: where two of its edges meet between them, it is that much nearer to exact.
 */
export const glideCoverSteps = 8
/**
 * How much of a change a block whose text it wraps differently takes to dissolve from its old wrap into its new one,
 * on each side of the turn (`rewrapPresence`): short, so a page of rewrapped rows never dims together.
 */
export const glideRewrapFade = 0.25
/** How far, CSS px, a block may move while a kit frame is measured at an eased height and still be where it was: rounding. */
export const frameGlideSteadyPx = 0.5
/** How far, CSS px, past the page a mark nothing clips can reach, as the bounds of where it shows: further than any page. */
export const glideUnclippedReachPx = 1e9
