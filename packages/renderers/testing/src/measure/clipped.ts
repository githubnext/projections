// Lines of text a box around them clips away, as a clamp (`-webkit-line-clamp`) hides the lines past its limit.

/**
 * Whether a box drawn at `rect` is wholly clipped away by a box from `from` out to `to` (excluded) that clips its
 * overflow: none of it shows, as the lines past a clamp's limit don't, though their boxes are still laid out.
 */
export function clippedAway(rect: {top: number; bottom: number; left: number; right: number}, from: Element | null, to: Element): boolean {
  for (let node = from; node && node !== to; node = node.parentElement) {
    const style = getComputedStyle(node)
    if (style.overflowX === 'visible' && style.overflowY === 'visible') continue
    const box = node.getBoundingClientRect()
    if (rect.bottom <= box.top || rect.top >= box.bottom || rect.right <= box.left || rect.left >= box.right) return true
  }
  return false
}
