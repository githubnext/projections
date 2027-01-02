// Where a clip an animation moves lets a block show (for the motion recorder, measure/motion.ts): what the kit's page
// glide draws growing into a list's gap, or shrinking out of it, comes or goes as a fading item does.
import {motionClipSlackPx} from '../constants.js'

/** Whether an animation of `element`'s own, still under way, moves its `clip-path`. */
const movesClip = (element: Element) =>
  element
    .getAnimations()
    .some(
      animation =>
        animation.playState !== 'finished' &&
        animation.effect instanceof KeyframeEffect &&
        animation.effect.getKeyframes().some(keyframe => typeof keyframe.clipPath === 'string'),
    )

/** Where a clip lets a block show on screen, CSS px. */
export interface ClipWindow {
  left: number
  top: number
  right: number
  bottom: number
}

/** Where `element`'s own clip, moved by an animation, lets it show now, on screen; undefined without one moving. */
function clipWindow(element: Element): ClipWindow | undefined {
  if (!movesClip(element)) return undefined
  const box = element.getBoundingClientRect()
  const values = /^inset\(([^)]*)\)/u.exec(getComputedStyle(element).clipPath)?.[1]?.split(' ').map(Number.parseFloat)
  if (values === undefined || values.length === 0) return box
  const [top = 0, right = top, bottom = top, left = right] = values
  // Its clip is in its own px: as much larger on screen as it is drawn.
  const across = element instanceof HTMLElement && element.offsetWidth ? box.width / element.offsetWidth : 1
  const down = element instanceof HTMLElement && element.offsetHeight ? box.height / element.offsetHeight : 1
  return {left: box.left + left * across, top: box.top + top * down, right: box.right - right * across, bottom: box.bottom - bottom * down}
}

/**
 * Whether a clip an animation moves (`clip-path` keyframes), of `element` or of a block it sits in, cuts `box`, the
 * item's box on screen: the item is growing into the room a list opens, or shrinking out of the room it closes, as the
 * kit's page glide draws what only one scope has. Such an item comes or goes as a fading one does, so it counts as
 * fading; one the clip shows whole doesn't. `cache` holds each element's clip window for the frame.
 */
export function clipping(element: Element, box: ClipWindow, cache: Map<Element, ClipWindow | null>): boolean {
  for (let each: Element | null = element; each; each = each.parentElement) {
    let window = cache.get(each)
    if (window === undefined) {
      window = clipWindow(each) ?? null
      cache.set(each, window)
    }
    if (!window) continue
    const cut =
      box.left < window.left - motionClipSlackPx ||
      box.top < window.top - motionClipSlackPx ||
      box.right > window.right + motionClipSlackPx ||
      box.bottom > window.bottom + motionClipSlackPx
    if (cut) return true
  }
  return false
}
