// A view change of a page laid out by the browser (a list, a table, a stack of sections): each block moves from where
// the old view drew it to where the new one does, on the clock graph view changes move on (`viewChangeDuration`,
// `viewChangeMix`), what only the new view draws fades in where it goes, or opens out of the fold that stood for it, and
// what only the old one drew fades out where it was, or closes into the fold that now stands for it.
// Framework-free: the React shell measures the boxes (`react/scope-glide.ts`) and plays the plan this returns.
import type {Point} from './edge-arrows.js'
import {openingPresence, viewChangeDuration, viewChangeMix} from './graph-canvas/view-change.js'
import {smoothstep} from './motion.js'
import {glideKeyframes, glideLeastMovePx, viewChangeArrives} from './constants.js'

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
   * Whether it moves itself across a view change (the SDK's `ownViewChange`): it is carried as far as the block it sits
   * in moves, and no further, its own move left to it.
   */
  own?: boolean | undefined
}

/**
 * How one block moves: it starts `offset` CSS px from where the new view puts it, relative to the block it sits in (which
 * carries it the rest of the way), and eases to it; `arrives` when only the new view draws it, which fades it in where
 * it goes, or, when `opens`, out of the fold that stood for it as it moves out of the fold's place.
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
  /**
   * For a block that arrives where it goes, how far through the change (0 to 1) it may begin to show: later than
   * `viewChangeArrives` when what clips it has yet to grow over its place (`arrivalPresence`).
   */
  shows?: number | undefined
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
 * (`now`), and each block only the new view draws fading in, from the fold that stood for it (`from`) where there was
 * one. A block moves with the block it sits in, so only what moves within its parent gets a step of its own: an item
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
    const source = item.was ?? item.from
    const start = source && !item.own ? {x: source.x - item.now.x, y: source.y - item.now.y} : carried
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
    steps.push({key: item.key, offset: moves ? offset : origin, arrives: !item.was, opens: !item.was && item.from !== undefined})
  }
  return {steps, duration: viewChangeDuration(travel), travel}
}

/**
 * How present a block that arrives is, `mix` of the way through the change: out of its fold, or where it goes, fading in
 * from `shows` (`viewChangeArrives` unless what clips it makes room for it later) to the end.
 */
export function arrivalPresence(mix: number, opens: boolean, shows = viewChangeArrives): number {
  if (opens) return openingPresence(mix)
  if (shows >= 1) return mix >= 1 ? 1 : 0
  return smoothstep(Math.min(1, Math.max(0, (mix - shows) / (1 - shows))))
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
 * A block that leaves: drawn where the old view had it (`was`), fading out, and moving into the fold that now presents
 * it (`into`), where there is one. Its frames over the change, as `glideFrames`: `x` and `y` how far from where it was,
 * and `mix` how far through the change it is (0 to 1).
 */
export function departureFrames(
  was: GlideBox,
  into: GlideBox | undefined,
  duration: number,
): {offset: number; x: number; y: number; opacity: number; mix: number}[] {
  return Array.from({length: glideKeyframes + 1}, (_, index) => {
    const offset = index / glideKeyframes
    const mix = departureMix(index, duration)
    const [x, y] = into ? [(into.x - was.x) * mix, (into.y - was.y) * mix] : [0, 0]
    return {offset, x, y, opacity: departurePresence(mix, into !== undefined), mix}
  })
}

/** A step's frame `mix` (0 to 1) of the way: how far from its place it is drawn, and how present. */
export function glideFrame<K>(step: GlideStep<K>, mix: number): {offset: Point; opacity: number} {
  const rest = 1 - mix
  // Landed, a block is drawn exactly where it goes, never at -0.
  const offset = rest > 0 ? {x: step.offset.x * rest, y: step.offset.y * rest} : origin
  return {offset, opacity: step.arrives ? arrivalPresence(mix, step.opens, step.shows) : 1}
}

/**
 * How far through the change (0 to 1) each of a glide's `glideKeyframes` + 1 frames is, evenly spaced in time over
 * `duration` on the view change clock (`viewChangeMix`), the last exactly 1.
 */
export function glideMixes(duration: number): number[] {
  return Array.from({length: glideKeyframes + 1}, (_, index) =>
    index === glideKeyframes ? 1 : viewChangeMix((index / glideKeyframes) * duration, duration),
  )
}

/**
 * A step's frames over its plan's duration, evenly spaced in time (`glideKeyframes` of them), each eased on the view
 * change clock (`viewChangeMix`): for a player that interpolates linearly between them, such as the Web Animations API.
 * `opacity` is the block's own opacity once it has arrived.
 */
export function glideFrames<K>(
  step: GlideStep<K>,
  duration: number,
  opacity = 1,
): {offset: number; x: number; y: number; opacity: number}[] {
  return glideMixes(duration).map((mix, index) => {
    const frame = glideFrame(step, mix)
    return {offset: index / glideKeyframes, x: frame.offset.x, y: frame.offset.y, opacity: frame.opacity * opacity}
  })
}
