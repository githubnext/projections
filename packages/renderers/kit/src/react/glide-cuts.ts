// What a page glide's moving clip hides of a block (react/scope-glide.ts): read from a glide a switch reverses partway,
// so the next glide starts each block from as much of it as showed, and drawn as a block's `clip-path`.
import type {GlideAxis, GlideGapInset} from '../glide-gaps.js'
import type {GlideBox} from '../scope-glide.js'
import {gapCrossOverflowPx} from '../constants/glide-gaps.js'
import {glides} from './glide-stop.js'
import {drawnScale} from './layout-size.js'

/** How much of a block a glide's clip hides at each side, on screen, CSS px: 0 where it hides nothing. */
export interface GlideCut {
  /** Hidden from its top edge. */
  top: number
  /** Hidden from its right edge. */
  right: number
  /** Hidden from its bottom edge. */
  bottom: number
  /** Hidden from its left edge. */
  left: number
}

/** Whether `animation` is one of a glide's that moves a clip (`gapClip`). */
const movesClip = (animation: Animation) =>
  glides.has(animation) &&
  animation.effect instanceof KeyframeEffect &&
  animation.effect.getKeyframes().some(keyframe => typeof keyframe.clipPath === 'string')

/**
 * What a glide's moving clip hides of each block under `root` now, on screen: the blocks caught growing into a gap or
 * shrinking out of one, a glide drawn leaving included, by a switch reversed partway.
 */
export function cutsUnder(root: Element): Map<Element, GlideCut> {
  const cuts = new Map<Element, GlideCut>()
  for (const animation of root.getAnimations({subtree: true})) {
    const target = animation.effect instanceof KeyframeEffect ? animation.effect.target : null
    if (!target || cuts.has(target) || !movesClip(animation)) continue
    const values = /^inset\(([^)]*)\)/u.exec(getComputedStyle(target).clipPath)?.[1]?.split(' ').map(Number.parseFloat)
    if (values === undefined || values.length === 0) continue
    const [top = 0, right = top, bottom = top, left = right] = values
    const scale = drawnScale(target)
    cuts.set(target, {
      top: Math.max(0, top) * scale.y,
      right: Math.max(0, right) * scale.x,
      bottom: Math.max(0, bottom) * scale.y,
      left: Math.max(0, left) * scale.x,
    })
  }
  return cuts
}

/** What of `box` shows past what `cut` hides of it. */
export function shownOf(box: GlideBox, cut: GlideCut): GlideBox {
  return {
    x: box.x + cut.left,
    y: box.y + cut.top,
    width: Math.max(0, box.width - cut.left - cut.right),
    height: Math.max(0, box.height - cut.top - cut.bottom),
  }
}

/** The `clip-path` hiding `cut` of a block, in its own px (`scale`), and nothing past a side it doesn't cut. */
export function cutClip(cut: GlideCut, scale: {x: number; y: number}): string {
  const side = (value: number, unit: number) => `${value > 0 ? value / unit : -gapCrossOverflowPx}px`
  return `inset(${side(cut.top, scale.y)} ${side(cut.right, scale.x)} ${side(cut.bottom, scale.y)} ${side(cut.left, scale.x)})`
}

/**
 * The `clip-path` that hides `inset` of a block at its start and its end along `axis` (`glideGapInset`), in its own px
 * (`unit`, how much larger than them it is drawn), and nothing across it (`gapCrossOverflowPx`), so only the room its
 * list gives it shows.
 */
export function gapClip(axis: GlideAxis, inset: GlideGapInset, unit: number): string {
  const [start, end] = [`${inset.start / unit}px`, `${inset.end / unit}px`]
  const across = `${-gapCrossOverflowPx}px`
  return axis === 'y' ? `inset(${start} ${across} ${end} ${across})` : `inset(${across} ${end} ${across} ${start})`
}

/**
 * Whether `element` is turned or slanted by its own transform (a rotation or skew): a window along its own axes isn't
 * one along its list's, so such a block keeps the fade rather than growing into its gap.
 */
export function turned(element: Element): boolean {
  const {transform} = getComputedStyle(element)
  if (transform === 'none' || transform === '') return false
  const matrix = new DOMMatrix(transform)
  return !matrix.is2D || matrix.b !== 0 || matrix.c !== 0
}
