// A view change of a page laid out by the browser (a list, a table, a stack of sections): each block moves from where
// the old view drew it to where the new one does, on the clock graph view changes move on (`viewChangeDuration`,
// `viewChangeMix`). In a list, what only one view draws travels with its neighbors and grows into, or shrinks out of,
// the gap they open or close (`glideGaps`); elsewhere, what only the new view draws fades in where it goes, or opens out
// of the fold that stood for it, and what only the old one drew fades out where it was, or closes into the fold that
// now stands for it.
// Framework-free: the React shell measures the boxes (`react/scope-glide.ts`) and plays the plan this returns.
import type {Point} from './edge-arrows.js'
import {openingPresence, viewChangeDuration, viewChangeMix} from './graph-canvas/view-change.js'
import {smoothstep} from './motion.js'
import {glideKeyframes, glideLeastMovePx, viewChangeArrives} from './constants.js'
import {glideGapInset, type GlideGapInset, type GlideGapPlace} from './glide-gaps.js'

/** An element's border box on screen, CSS px. */
export interface GlideBox {
  /** Its left edge. */
  x: number
  /** Its top edge. */
  y: number
  /** Its width. */
  width: number
  /** Its height. */
  height: number
}

/** One block of the page across a view change, in document order: a block after the block it sits in. */
export interface GlideItem<K> {
  /** The block: what its step names. */
  key: K
  /** The nearest block it sits in, which carries it. */
  parent?: K | undefined
  /** Its box in the old view; absent when only the new view draws it. */
  was?: GlideBox | undefined
  /** Its box in the new view. */
  now: GlideBox
  /** For a block only the new view draws, the box of the fold that stood for it in the old view, which it opens out of. */
  from?: GlideBox | undefined
  /**
   * For a block only the new view draws in a list, where it starts in the gap its neighbors leave it (`glideGaps`),
   * which it grows into as they open it: it travels with them rather than fading in where it goes, or out of a fold.
   */
  gap?: GlideGapPlace | undefined
  /**
   * Whether it moves itself across a view change (the SDK's `ownViewChange`): it is carried as far as the block it sits
   * in moves, and no further, its own move left to it.
   */
  own?: boolean | undefined
}

/**
 * How one block moves: it starts `offset` CSS px from where the new view puts it, relative to the block it sits in (which
 * carries it the rest of the way), and eases to it; `arrives` when only the new view draws it, which grows it into the
 * gap its neighbors open (`gap`), or else fades it in where it goes, or, when `opens`, out of the fold that stood for it
 * as it moves out of the fold's place.
 */
export interface GlideStep<K> {
  /** The block that moves. */
  key: K
  /** Where it starts, CSS px from where the new view puts it, relative to the block it sits in. */
  offset: Point
  /** Whether only the new view draws it, so it fades in. */
  arrives: boolean
  /** Whether it arrives out of the fold that stood for it. */
  opens: boolean
  /** For an arrival in a list, the gap it grows into (`glideGaps`): drawn whole, shown through a widening window (`glideGapInset`). */
  gap?: GlideGapPlace | undefined
}

/** What a view change of a page plays: each block that moves or arrives, and how long it takes, ms. */
export interface GlidePlan<K> {
  /** Each block that moves or arrives, in document order. */
  steps: GlideStep<K>[]
  /** Longer the farther its farthest block travels (`viewChangeDuration`). */
  duration: number
  /** How far its farthest block travels, CSS px. */
  travel: number
}

const origin: Point = {x: 0, y: 0}

/**
 * How a page moves from one view to the next: each block both views draw from where it was (`was`) to where it is
 * (`now`), and each block only the new view draws growing into the gap its neighbors open (`gap`), or else fading in,
 * from the fold that stood for it (`from`) where there was one. A block moves with the block it sits in, so only what moves within its parent gets a step of its own: an item
 * shown above a list moves the list's later items, and each carries what it holds. A block that moves itself (`own`)
 * is only carried. A block that moves less than
 * `glideLeastMovePx` doesn't move. The plan takes as long as its farthest block's travel needs.
 */
export function planGlide<K>(items: Iterable<GlideItem<K>>): GlidePlan<K> {
  // Where each block starts, from where it ends, on screen: as its parent does, when it arrives without a fold.
  const starts = new Map<K, Point>()
  const arriving = new Set<K>()
  const steps: GlideStep<K>[] = []
  let travel = 0
  for (const item of items) {
    const carried = (item.parent === undefined ? undefined : starts.get(item.parent)) ?? origin
    const start = item.own ? carried : startOf(item, carried)
    starts.set(item.key, start)
    if (item.own) continue
    if (!item.was) arriving.add(item.key)
    // A block inside one that arrives arrives with it.
    if (item.parent !== undefined && arriving.has(item.parent)) {
      arriving.add(item.key)
      continue
    }
    const offset = {x: start.x - carried.x, y: start.y - carried.y}
    const moves = Math.max(Math.abs(offset.x), Math.abs(offset.y)) >= glideLeastMovePx
    if (item.was && !moves) continue
    travel = Math.max(travel, Math.hypot(start.x, start.y))
    const gap = item.was ? undefined : item.gap
    const step: GlideStep<K> = {
      key: item.key,
      offset: moves ? offset : origin,
      arrives: !item.was,
      opens: !item.was && !gap && item.from !== undefined,
    }
    steps.push(gap ? {...step, gap} : step)
  }
  return {steps, duration: viewChangeDuration(travel), travel}
}

/** Where a block starts, from where it ends, on screen: from its old box, its gap, or the fold it opens out of; else as its parent does (`carried`). */
function startOf<K>(item: GlideItem<K>, carried: Point): Point {
  if (item.was) return {x: item.was.x - item.now.x, y: item.was.y - item.now.y}
  else if (item.gap) return item.gap.offset
  else if (item.from) return {x: item.from.x - item.now.x, y: item.from.y - item.now.y}
  else return carried
}

/** How present a block that arrives is, `mix` of the way through the change: out of its fold, or where it goes. */
export function arrivalPresence(mix: number, opens: boolean): number {
  if (opens) return openingPresence(mix)
  return smoothstep(Math.min(1, Math.max(0, (mix - viewChangeArrives) / (1 - viewChangeArrives))))
}

/**
 * How present a block that leaves is, `mix` of the way through the change: an arrival played backwards, so it is gone
 * by the time what arrives begins to show, or, when it `closes` into the fold that now stands for it, as that fold
 * takes it in.
 */
export function departurePresence(mix: number, closes: boolean): number {
  return arrivalPresence(1 - mix, closes)
}

/** How far through the change a departure's keyframe `index` is: exactly where it was first and gone last. */
function departureMix(index: number, duration: number): number {
  if (index === 0) return 0
  if (index === glideKeyframes) return 1
  return viewChangeMix((index / glideKeyframes) * duration, duration)
}

/**
 * A block that leaves: drawn where the old view had it (`was`). In a list (`gap`, from `glideGaps`), it travels with its
 * neighbors, drawn whole, shrinking out of the gap they close (`inset`, how much of it is hidden at each side along the
 * list's axis, CSS px on screen, `glideGapInset`); elsewhere, it fades out, moving into the fold that now presents it (`into`), where
 * there is one. Its frames over the change, as `glideFrames`: `x` and `y` how far from where it was, and `mix` how far
 * through the change it is (0 to 1).
 */
export function departureFrames(
  was: GlideBox,
  into: GlideBox | undefined,
  duration: number,
  gap?: GlideGapPlace,
): {offset: number; x: number; y: number; opacity: number; mix: number; inset?: GlideGapInset}[] {
  return Array.from({length: glideKeyframes + 1}, (_, index) => {
    const offset = index / glideKeyframes
    const mix = departureMix(index, duration)
    if (gap) return {offset, x: gap.offset.x * mix, y: gap.offset.y * mix, opacity: 1, mix, inset: glideGapInset(gap, mix)}
    const [x, y] = into ? [(into.x - was.x) * mix, (into.y - was.y) * mix] : [0, 0]
    return {offset, x, y, opacity: departurePresence(mix, into !== undefined), mix}
  })
}

/**
 * A step's frame `mix` (0 to 1) of the way: how far from its place it is drawn, how present, and, for an arrival in a
 * gap, how much of it is hidden at its start and end along its list's axis (`inset`, CSS px on screen, `glideGapInset`).
 */
export function glideFrame<K>(step: GlideStep<K>, mix: number): {offset: Point; opacity: number; inset?: GlideGapInset} {
  const rest = 1 - mix
  // Landed, a block is drawn exactly where it goes, never at -0.
  const offset = rest > 0 ? {x: step.offset.x * rest, y: step.offset.y * rest} : origin
  if (step.gap) return {offset, opacity: 1, inset: glideGapInset(step.gap, mix)}
  return {offset, opacity: step.arrives ? arrivalPresence(mix, step.opens) : 1}
}

/**
 * A step's frames over its plan's duration, evenly spaced in time (`glideKeyframes` of them), each eased on the view
 * change clock (`viewChangeMix`): for a player that interpolates linearly between them, such as the Web Animations API.
 * `opacity` is the block's own opacity once it has arrived. An arrival in a gap has its `inset` at each frame too,
 * which, like its offset, is linear in the eased mix, so a player's interpolation between frames draws it exactly.
 */
export function glideFrames<K>(
  step: GlideStep<K>,
  duration: number,
  opacity = 1,
): {offset: number; x: number; y: number; opacity: number; inset?: GlideGapInset}[] {
  return Array.from({length: glideKeyframes + 1}, (_, index) => {
    const offset = index / glideKeyframes
    const mix = index === glideKeyframes ? 1 : viewChangeMix(offset * duration, duration)
    const frame = glideFrame(step, mix)
    const drawn = {offset, x: frame.offset.x, y: frame.offset.y, opacity: frame.opacity * opacity}
    return frame.inset === undefined ? drawn : {...drawn, inset: frame.inset}
  })
}
