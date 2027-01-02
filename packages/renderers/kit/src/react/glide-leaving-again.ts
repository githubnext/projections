// What a page glide was drawing leaving that the next view doesn't draw again (react/scope-glide.ts): a switch reversed
// or redirected partway. Each copy leaves again with its list's new gaps, held where its last glide had it, on the new
// glide's clock, its mask staying with what clips it.
import type {GlideGapBlock, GlideGapPlace} from '../glide-gaps.js'
import {departureFrames, type GlideItem} from '../scope-glide.js'
import {viewChangeAnimationId} from '@githubnext/projections-renderer-sdk/presentation'
import {gapClip} from './glide-cuts.js'
import {startOn, startsBefore, type LeavingCopy, type Returning} from './glide-returning.js'
import {handedOver, leaving as leavingAnimations} from './glide-stop.js'
import {drawnScale} from './layout-size.js'
import {copyClips} from './scope-ghosts.js'

/** A copy the last glide was drawing leaving that this view doesn't draw again, and the block its original sat in. */
export interface StillLeaving extends LeavingCopy {
  holder: Element
}

/** The copies the last glide was drawing leaving that no block of this view took (`drawnAgain`), each with its holder. */
export function stillLeaving(returning: Returning, holders: WeakMap<Element, Element>): StillLeaving[] {
  return [...returning.copies.values()].flat().flatMap(copy => {
    const holder = holders.get(copy.copy)
    return holder ? [{...copy, holder}] : []
  })
}

/** Where a block is in its list on screen, down then across: where what showed of it starts, even if nothing did. */
function placeOf(block: GlideGapBlock<Element>): [number, number] | undefined {
  const box = block.shown ?? block.was
  return box && [box.y, box.x]
}

/**
 * `listed`, a list's blocks in the old view's order, with the copies still leaving in it (`leaving`) put in by where
 * they show, down then across: each before the first block whose window starts after it, one that shows nothing
 * included, as the window it shows nothing through still has its place. A copy that shows nothing stays out.
 */
export function withLeaving(
  listed: readonly GlideGapBlock<Element>[],
  leaving: readonly GlideGapBlock<Element>[],
): GlideGapBlock<Element>[] {
  const merged = [...listed]
  for (const block of leaving) {
    const start = startOn(block)
    if (!start) continue
    const index = merged.findIndex(other => {
      const at = placeOf(other)
      return at !== undefined && !startsBefore(at, start)
    })
    merged.splice(index < 0 ? merged.length : index, 0, block)
  }
  return merged
}

/**
 * How far what clips each copy (`copyClips`) moves in this glide, from where the capture had it to where this view puts
 * it (`drawn`, the page's blocks now); undefined for a copy nothing clips, or whose clipper arrives.
 */
export function clipMovesIn(drawn: ReadonlyMap<Element, GlideItem<Element>>): (copy: Element) => {x: number; y: number} | undefined {
  return copy => {
    const clipper = copyClips.get(copy)
    const moved = clipper && drawn.get(clipper)
    return moved?.was && {x: moved.now.x - moved.was.x, y: moved.now.y - moved.was.y}
  }
}

/** Each copy still leaving (`leavers`) that has a place in its list's new gaps (`gaps`) leaves again (`leaveAgain`). */
export function leaveAllAgain(
  leavers: readonly StillLeaving[],
  gaps: ReadonlyMap<Element, GlideGapPlace>,
  duration: number,
  scale: {x: number; y: number},
  clipMoves: (copy: Element) => {x: number; y: number} | undefined,
): Animation[] {
  return leavers.flatMap(leaver => {
    const gap = gaps.get(leaver.copy)
    return gap ? leaveAgain(leaver, gap, duration, scale, clipMoves(leaver.copy)) : []
  })
}

/**
 * A copy still leaving (`leaver`) leaves again, with its list, in its new gap (`gap`), on this glide's clock (`duration`
 * ms): held where its last glide had it, it moves on from there (by `scale`, how much larger than its own px the page
 * is drawn) and shrinks out of its gap through its window, in its own px. Once it has left, its last glide lets it go.
 */
export function leaveAgain(
  leaver: StillLeaving,
  gap: GlideGapPlace,
  duration: number,
  scale: {x: number; y: number},
  clipMoves?: {x: number; y: number},
): Animation[] {
  const {copy, box} = leaver
  const held = copy.getAnimations()
  // Where its mask (the clip of what held it, `clipTo`) is as it is held, before its last glide lets it go.
  const mask = clipMoves === undefined ? undefined : maskAt(copy)
  // Held where it is, off its last glide's clock.
  for (const animation of held) {
    animation.pause()
    handedOver.add(animation)
  }
  const frames = departureFrames(box, undefined, duration, gap)
  const own = drawnScale(copy)
  const unit = gap.axis === 'y' ? own.y : own.x
  const timing = {duration, id: viewChangeAnimationId, fill: 'forwards' as const}
  const moving = copy.animate(
    frames.map(({offset, x, y}) => ({offset, translate: `${x / scale.x}px ${y / scale.y}px`})),
    {...timing, composite: 'add'},
  )
  const window = copy.animate(
    frames.map(({offset, inset = {start: 0, end: 0}}) => ({offset, clipPath: gapClip(gap.axis, inset, unit)})),
    timing,
  )
  const started = [moving, window]
  if (mask !== undefined && clipMoves !== undefined) {
    // The mask moves against the copy, as far as the copy moves past what clips it, so the clip stays with that block.
    const masking = frames.map(({offset, x, y, mix}) => ({
      offset,
      maskPosition: `${mask.x - (x - clipMoves.x * mix) / scale.x}px ${mask.y - (y - clipMoves.y * mix) / scale.y}px${mask.rest}`,
    }))
    started.push(copy.animate(masking, timing))
  }
  for (const animation of started) leavingAnimations.add(animation)
  void Promise.allSettled(started.map(animation => animation.finished)).then(() => {
    for (const animation of held) animation.cancel()
  })
  return started
}

/** Where `copy`'s first mask layer is now, its own px, and the positions of the layers after it (`, …`). */
function maskAt(copy: Element): {x: number; y: number; rest: string} | undefined {
  const position = getComputedStyle(copy).maskPosition
  const [first, ...others] = position.split(',')
  const [x, y] = (first ?? '').trim().split(/\s+/u).map(Number.parseFloat)
  if (x === undefined || y === undefined || Number.isNaN(x) || Number.isNaN(y)) return undefined
  return {x, y, rest: others.length ? `,${others.join(',')}` : ''}
}
