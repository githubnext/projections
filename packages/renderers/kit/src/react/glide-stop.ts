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
/**
 * The animations of what a glide was drawing leaving that the next glide took over (`leaveAgain`): held where they
 * are, no longer stepped on their own glide's clock.
 */
export const handedOver = new WeakSet<Animation>()

/** Cancels the glide under `root`, if one plays: its blocks drawn where the view puts them, what it drew leaving gone. A renderer's own moves play on. */
export function stopGlide(root: Element): void {
  for (const animation of root.getAnimations({subtree: true})) if (glides.has(animation)) animation.cancel()
  for (const layer of root.querySelectorAll(`:scope > [${glideGhostAttribute}]`)) layer.remove()
}

/** Cancels the moves of the glide under `root`, letting what it draws leaving go on fading out: a glide replaces it. */
export function stopMoves(root: Element): void {
  for (const animation of root.getAnimations({subtree: true})) if (glides.has(animation) && !leaving.has(animation)) animation.cancel()
}

/** Whether the page under `root` draws the item `id` itself, outside what a glide draws leaving. */
const drawsAgain = (root: Element, id: string) =>
  [...root.querySelectorAll(`[data-entity-id="${CSS.escape(id)}"]`)].some(element => !element.closest(`[${glideGhostAttribute}]`))

/**
 * Takes away what a ghost still fading out under `root` draws of an item the page draws again (a switch reversed
 * mid-fade), so the item isn't drawn twice: the ghost, where it is that item; else the part of it that is, hidden in
 * place, so the rest of the ghost (a region's other items) fades on as it was. Other ghosts fade on.
 */
export function dropReturning(root: Element): void {
  for (const layer of root.querySelectorAll(`:scope > [${glideGhostAttribute}]`)) {
    for (const ghost of layer.querySelectorAll('*')) {
      const animations = ghost.getAnimations().filter(animation => leaving.has(animation))
      if (!animations.length) continue
      const id = ghost.getAttribute('data-entity-id')
      if (id !== null && drawsAgain(root, id)) {
        for (const animation of animations) animation.cancel()
        ghost.remove()
        continue
      }
      for (const part of ghost.querySelectorAll('[data-entity-id]')) {
        const named = part.getAttribute('data-entity-id')
        if (named !== null && part instanceof HTMLElement && drawsAgain(root, named)) part.style.visibility = 'hidden'
      }
    }
  }
}
