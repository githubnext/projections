// Stopping the page's glide across a change of scope (react/scope-glide.ts): all of it, under reduced motion; or, as a
// glide replaces it, its moves, leaving what it draws leaving to fade on, but for what the page draws again.
import {glideGhostAttribute} from '../constants/glide-ghosts.js'

/**
 * The animations the page's glide started: a renderer's own view change carries `viewChangeAnimationId` too, so a check
 * waits for it, and the glide stops only its own.
 */
export const glides = new WeakSet<Animation>()
/** The animations of what a glide draws leaving: a glide that replaces it lets them finish (`playGlide`). */
export const leaving = new WeakSet<Animation>()

/** Cancels the glide under `root`, if one plays: its blocks drawn where the view puts them, what it drew leaving gone. A renderer's own moves play on. */
export function stopGlide(root: Element): void {
  for (const animation of root.getAnimations({subtree: true})) if (glides.has(animation)) animation.cancel()
  for (const layer of root.querySelectorAll(`:scope > [${glideGhostAttribute}]`)) layer.remove()
}

/** Cancels the moves of the glide under `root`, letting what it draws leaving go on fading out: a glide replaces it. */
export function stopMoves(root: Element): void {
  for (const animation of root.getAnimations({subtree: true})) if (glides.has(animation) && !leaving.has(animation)) animation.cancel()
}

/**
 * Takes away each ghost still fading out under `root` whose item the page draws again (a switch reversed mid-fade),
 * so the item isn't drawn twice; what else is leaving fades on.
 */
export function dropReturning(root: Element): void {
  for (const layer of root.querySelectorAll(`:scope > [${glideGhostAttribute}]`)) {
    for (const ghost of layer.querySelectorAll('[data-entity-id]')) {
      const animations = ghost.getAnimations().filter(animation => leaving.has(animation))
      const id = ghost.getAttribute('data-entity-id')
      if (!animations.length || id === null) continue
      const drawn = [...root.querySelectorAll(`[data-entity-id="${CSS.escape(id)}"]`)].some(
        element => !element.closest(`[${glideGhostAttribute}]`),
      )
      if (!drawn) continue
      for (const animation of animations) animation.cancel()
      ghost.remove()
    }
  }
}
