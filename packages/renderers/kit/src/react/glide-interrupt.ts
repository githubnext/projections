// A change of scope that replaces one still playing (a switch reversed mid-glide), where a block drawn again because
// its text rewraps (glide-rewrap.ts) still shows its old wrap: what shows of the block is that copy, not the block,
// which waits hidden for the turn. The next glide measures the block where the copy is, as the copy is, and takes the
// copy away, drawing the block from there itself.
import {viewChangeAnimationId} from '@githubnext/projections-renderer-sdk/presentation'
import type {GlideBox, GlideItem} from '../scope-glide.js'
import {glideMixes} from '../glide-reveal.js'
import {glideGhostAttribute} from '../constants/glide-ghosts.js'
import {textLines} from './glide-rewrap.js'

/** Each block drawn again, by the copy of its old wrap a glide draws leaving (`drawGhosts`). */
export const oldWrapCopies = new WeakMap<Element, Element>()
/** The copies in `oldWrapCopies`: what a glide that replaces theirs takes away. */
const copies = new WeakSet<Element>()
/** How present each block measured where its old wrap showed was drawn: where the next glide fades it on from. */
const resumed = new WeakMap<Element, number>()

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
 * draws it: its box and lines (`boxes`, `lines`) and those of what it holds, and how present it is (`opacities`). How
 * present the copy is drawn on the page, under all that holds it, is what the next glide resumes the block from.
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
    resumed.set(element, onPage(copy))
  }
}

/** How present `element` is drawn on the page: its own opacity and that of everything holding it. */
function onPage(element: Element): number {
  let present = 1
  for (let at: Element | null = element; at; at = at.parentElement) present *= Number(getComputedStyle(at).opacity)
  return present
}

/**
 * The animations that fade each block among `items` measured where its old wrap showed (`measureOldWraps`) on from as
 * present as that copy was to its own opacity over a glide `duration` ms long, as far through as the glide is at each of
 * its frames: but for one drawn again (`redrawn`), whose own copy is drawn that present.
 */
export function resumeAnimations(
  items: readonly GlideItem<Element>[],
  redrawn: (element: Element) => boolean,
  duration: number,
): Animation[] {
  const mixes = glideMixes(duration)
  const last = Math.max(1, mixes.length - 1)
  return items.flatMap(({key}) => {
    const shown = resumed.get(key)
    if (shown === undefined) return []
    resumed.delete(key)
    if (redrawn(key)) return []
    const own = Number(getComputedStyle(key).opacity)
    // The copy was drawn `shown` present on the page; the block, under what holds it, starts as present.
    const around = key.parentElement ? onPage(key.parentElement) : 1
    const from = around > 0 ? Math.min(own, shown / around) : own
    const keyframes = mixes.map((mix, index) => ({offset: index / last, opacity: from + (own - from) * mix}))
    return [key.animate(keyframes, {duration, id: viewChangeAnimationId})]
  })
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
