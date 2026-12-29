// A change of scope that replaces one still playing (a switch reversed mid-glide), where a block drawn again because
// its text rewraps (glide-rewrap.ts) still shows its old wrap: what shows of the block is that copy, not the block,
// which waits hidden for the turn. The next glide measures the block where the copy is, as the copy is, and takes the
// copy away, drawing the block from there itself.
import type {GlideBox} from '../scope-glide.js'
import {glideGhostAttribute} from '../constants/glide-ghosts.js'
import {textLines} from './glide-rewrap.js'

/** Each block drawn again, by the copy of its old wrap a glide draws leaving (`drawGhosts`). */
export const oldWrapCopies = new WeakMap<Element, Element>()
/** The copies in `oldWrapCopies`: what a glide that replaces theirs takes away. */
const copies = new WeakSet<Element>()

/** Remembers `copy` as the old wrap of `block`, drawn leaving. */
export function rememberOldWrap(block: Element, copy: Element): void {
  oldWrapCopies.set(block, copy)
  copies.add(copy)
}

/** Each pair of `block` and `copy` and of what each holds, child by child, but for what the copy doesn't draw. */
function pairs(block: Element, copy: Element): (readonly [Element, Element])[] {
  const held = [...block.children].flatMap((child, index) => {
    const copied = copy.children[index]
    if (!copied || getComputedStyle(copied).display === 'none') return []
    return pairs(child, copied)
  })
  return [[block, copy] as const, ...held]
}

/**
 * Measures each block among `found` whose old wrap still shows more than the block does where the copy is, as the copy
 * draws it: its box and lines (`boxes`, `lines`) and those of what it holds, and how present it is (`opacities`).
 */
export function measureOldWraps(
  found: readonly {element: Element}[],
  boxes: Map<Element, GlideBox>,
  lines: Map<Element, GlideBox[]>,
  opacities: Map<Element, number>,
): void {
  for (const {element} of found) {
    const copy = oldWrapCopies.get(element)
    if (!copy?.isConnected) continue
    const shown = Number(getComputedStyle(copy).opacity)
    if (Number(getComputedStyle(element).opacity) >= shown) continue
    for (const [block, copied] of pairs(element, copy)) {
      const {x, y, width, height} = copied.getBoundingClientRect()
      if (!width && !height) continue
      const at = {x, y, width, height}
      boxes.set(block, at)
      const laid = textLines(copied, at)
      if (laid.length) lines.set(block, laid)
      else lines.delete(block)
    }
    opacities.set(element, shown)
  }
}

/** Takes away the copies of old wraps under `root` that a glide drew: the glide that replaces it draws their blocks. */
export function dropOldWraps(root: Element): void {
  for (const layer of root.querySelectorAll(`:scope > [${glideGhostAttribute}]`)) {
    for (const ghost of layer.querySelectorAll('*')) {
      if (!copies.has(ghost)) continue
      for (const animation of ghost.getAnimations()) animation.cancel()
      ghost.remove()
    }
  }
}
