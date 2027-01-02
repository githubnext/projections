// Where a clip an animation moves lets a block show (for the motion recorder, measure/motion.ts): what the kit's page
// glide draws growing into a list's gap, or shrinking out of it, comes or goes as a fading item does.
import {motionClipSlackPx, percentWhole} from '../constants.js'

/**
 * Whether an animation of `element`'s own draws its `clip-path` now: under way, or finished and holding its last frame
 * (`fill: forwards`).
 */
const movesClip = (element: Element) =>
  element
    .getAnimations()
    .some(
      animation =>
        animation.effect instanceof KeyframeEffect &&
        animation.effect.getComputedTiming().progress !== null &&
        animation.effect.getKeyframes().some(keyframe => typeof keyframe.clipPath === 'string'),
    )

/** An `inset()` length in px: a percentage of `size`, the clip's reference box along its side, else px. */
const insetPx = (value: string, size: number) =>
  value.endsWith('%') ? (Number.parseFloat(value) / percentWhole) * size : Number.parseFloat(value)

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
  const sides = /^inset\(([^)]*)\)/u.exec(getComputedStyle(element).clipPath)?.[1]?.split(' round ')[0]?.trim().split(/\s+/u)
  if (sides === undefined || sides.length === 0) return box
  // Its clip is in its own px, against its own border box: as much larger on screen as it is drawn.
  const [width, height] = element instanceof HTMLElement ? [element.offsetWidth, element.offsetHeight] : [box.width, box.height]
  const across = width ? box.width / width : 1
  const down = height ? box.height / height : 1
  const [top = '0', right = top, bottom = top, left = right] = sides
  return {
    left: box.left + insetPx(left, width) * across,
    top: box.top + insetPx(top, height) * down,
    right: box.right - insetPx(right, width) * across,
    bottom: box.bottom - insetPx(bottom, height) * down,
  }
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
