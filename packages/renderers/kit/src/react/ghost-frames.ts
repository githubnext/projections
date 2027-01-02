// How a scope switch's ghost leaves (react/scope-ghosts.ts): its frames over the change, in a list with its neighbors,
// shrinking out of the gap they close, else fading out where it was, or into the fold that now presents it.
import {departureFrames, type GlideBox} from '../scope-glide.js'
import type {GlideGapPlace} from '../glide-gaps.js'
import type {MaskAt} from './ghost-clips.js'
import {gapClip, turned} from './glide-cuts.js'

/**
 * One frame of a ghost (`departureFrames`): where its mask is, where it is clipped as it moves (`MaskAt`), and, in a
 * list, the window it shows through as it shrinks out of its gap (`gapClip`).
 */
export interface GhostFrame {
  offset: number
  x: number
  y: number
  opacity: number
  maskPosition?: string
  clipPath?: string
}

/** The fold a ghost leaves into (`folds`, by its item `id`): none for one that leaves with its neighbors (`gap`). */
export function leavesInto(id: string | null, gap: GlideGapPlace | undefined, folds: ReadonlyMap<string, GlideBox>): GlideBox | undefined {
  if (gap || id === null) return undefined
  return folds.get(id)
}

/**
 * The gap a ghost leaves (`listed`, `glideGaps`) unless it has a clip of its own, which it keeps, or is turned by its own
 * transform (`turned`): those fade out instead.
 */
export function leavesGap(ghost: Element, listed: GlideGapPlace | undefined): GlideGapPlace | undefined {
  if (listed === undefined || getComputedStyle(ghost).clipPath !== 'none' || turned(ghost)) return undefined
  return listed
}

/**
 * A ghost's frames over `duration` (`departureFrames`): as present as it was drawn (`presence`), its mask moving with
 * what clipped it (`maskAt`), and, in a list (`gap`), the window it shows through in its own px (`scale`, how much
 * larger than them it is drawn, its own transform included).
 */
export function ghostFrames({
  was,
  into,
  gap,
  duration,
  presence,
  maskAt,
  scale,
}: {
  was: GlideBox
  into: GlideBox | undefined
  gap: GlideGapPlace | undefined
  duration: number
  presence: number
  maskAt: MaskAt | undefined
  scale: {x: number; y: number}
}): GhostFrame[] {
  const unit = gap?.axis === 'x' ? scale.x : scale.y
  return departureFrames(was, into, duration, gap).map(({mix, inset, ...each}) => ({
    ...each,
    opacity: each.opacity * presence,
    ...(maskAt ? {maskPosition: maskAt(each.x, each.y, mix)} : {}),
    ...(gap && inset !== undefined ? {clipPath: gapClip(gap.axis, inset, unit)} : {}),
  }))
}
