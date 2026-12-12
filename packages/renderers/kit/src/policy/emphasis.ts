// When a change's emphasis is drawn and when it is said: the kit's one emphasis policy, for its own components and every
// renderer. A drawing policy, so it lives in the kit; the SDK, which the kit builds on, can't import it.
import {emphasisThresholds} from '../constants.js'

/**
 * Whether a change's mark (its status badge, tint, accent or emphasized stroke) is drawn at this emphasis: above
 * `emphasisThresholds.drawn`. Below it a fading mark is left out rather than painted invisibly.
 */
export const isDrawn = (emphasis: number): boolean => emphasis > emphasisThresholds.drawn

/**
 * Whether a change's status is said to assistive technology at this emphasis: from `emphasisThresholds.announced`.
 * Below it a mark may still be faintly drawn, but a status that is barely visible isn't read out.
 */
export const isAnnounced = (emphasis: number): boolean => emphasis >= emphasisThresholds.announced

/**
 * Whether something fading in or out (a crossfaded glyph, an accent) is drawn at all at this opacity: above
 * `emphasisThresholds.present`.
 */
export const isShown = (opacity: number): boolean => opacity > emphasisThresholds.present
