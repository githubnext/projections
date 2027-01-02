// What a page glide was drawing leaving that the next view draws again (react/scope-glide.ts): a switch reversed
// partway. Each block starts from its leaving copy, where it was drawn and as much of it as showed, and takes its place
// in its list's old order.
import type {GlideGapBlock, GlideGapPlace} from '../glide-gaps.js'
import {departureFrames, type GlideBox, type GlideItem} from '../scope-glide.js'
import {glideKeyframes} from '../constants.js'
import {glideMixes} from '../glide-reveal.js'
import {viewChangeAnimationId} from '@githubnext/projections-renderer-sdk/presentation'
import {glideGhostAttribute} from '../constants/glide-ghosts.js'
import {cutClip, gapClip, type GlideCut} from './glide-cuts.js'
import {handedOver, leaving as leavingAnimations} from './glide-stop.js'
import {drawnScale} from './layout-size.js'

/** A block a glide was drawing leaving: where its copy was drawn, what of it showed, and the copy. */
export interface LeavingCopy {
  box: GlideBox
  cut: GlideCut
  copy: Element
}

/**
 * What names a block drawn leaving, or drawn again, across two glides: its item (`data-entity-id`), or, for a block that
 * names none (a fold row), its tag, classes and text. Blocks alike are told apart by their order.
 */
export function leavingKey(element: Element): string {
  const id = element.getAttribute('data-entity-id')
  if (id !== null) return `item ${id}`
  return `block ${element.localName}.${element.getAttribute('class') ?? ''} ${element.textContent}`
}

/**
 * The copies a glide was drawing leaving through a moving clip (`cuts`, what it hid of each block), by `leavingKey`,
 * each where it was drawn (`box`), in the order they were drawn, down then across.
 */
export function leavingCopies(
  cuts: ReadonlyMap<Element, GlideCut>,
  box: (element: Element) => GlideBox | undefined,
): Map<string, LeavingCopy[]> {
  const leaving = new Map<string, LeavingCopy[]>()
  for (const [element, cut] of cuts) {
    const drawn = box(element)
    if (!drawn || !element.closest(`[${glideGhostAttribute}]`)) continue
    const key = leavingKey(element)
    leaving.set(key, [...(leaving.get(key) ?? []), {box: drawn, cut, copy: element}])
  }
  for (const copies of leaving.values()) copies.sort((a, b) => a.box.y - b.box.y || a.box.x - b.box.x)
  return leaving
}

/** What a glide draws again from the copies the last one was drawing leaving, as it measures the new view. */
export interface Returning {
  /** The copies not yet taken, by `leavingKey`, in order. */
  copies: Map<string, LeavingCopy[]>
  /** What of each block drawn again its copy hid, which opens as the glide goes (`openingAnimations`). */
  cuts: Map<Element, GlideCut>
  /** The blocks drawn again, and what they hold. */
  returned: Set<Element>
}

/** Nothing drawn again yet, from the copies a glide was drawing leaving (`GlideCapture.leaving`). */
export function returningFrom(leaving: ReadonlyMap<string, readonly LeavingCopy[]>): Returning {
  return {copies: new Map([...leaving].map(([key, copies]) => [key, [...copies]])), cuts: new Map(), returned: new Set()}
}

/** Where a block with a box only the old view drew was, at `now` moved as `carrier` moves. */
function carried(now: GlideBox, carrier: GlideItem<Element>): GlideBox | undefined {
  if (!carrier.was) return undefined
  return {...now, x: now.x + carrier.was.x - carrier.now.x, y: now.y + carrier.was.y - carrier.now.y}
}

/**
 * Where `element`, which the old view didn't draw, was drawn all the same, if it was: inside a block drawn again (in
 * `carrier`), moving with it; or as a copy the last glide was drawing leaving, which it takes (off the page), starting
 * from where that copy was drawn, as much of it shown as was (`Returning.cuts`).
 */
export function drawnAgain(
  element: Element,
  now: GlideBox,
  carrier: GlideItem<Element> | undefined,
  returning: Returning,
): GlideBox | undefined {
  if (carrier && returning.returned.has(carrier.key)) {
    returning.returned.add(element)
    return carried(now, carrier)
  }
  const copy = returning.copies.get(leavingKey(element))?.shift()
  if (!copy) return undefined
  for (const animation of copy.copy.getAnimations()) animation.cancel()
  copy.copy.remove()
  returning.cuts.set(element, copy.cut)
  returning.returned.add(element)
  return copy.box
}

/** Each returning block's clip (`cuts`) opening to nothing over a glide `duration` ms long, on its clock. */
export function openingAnimations(cuts: ReadonlyMap<Element, GlideCut>, duration: number): Animation[] {
  return [...cuts].map(([element, cut]) => {
    const scale = drawnScale(element)
    const opening = glideMixes(duration).map((mix, index) => ({
      offset: index / glideKeyframes,
      clipPath: cutClip(
        {top: cut.top * (1 - mix), right: cut.right * (1 - mix), bottom: cut.bottom * (1 - mix), left: cut.left * (1 - mix)},
        scale,
      ),
    }))
    return element.animate(opening, {duration, id: viewChangeAnimationId})
  })
}

/** Where a block starts on screen, down then across, by what showed of it; undefined when nothing did. */
function startOn(block: GlideGapBlock<Element>): [number, number] | undefined {
  const box = block.shown ?? block.was
  if (!box || box.width <= 0 || box.height <= 0) return undefined
  return [box.y, box.x]
}

/** Whether `a` starts before `b` on screen, down then across. */
const startsBefore = ([ay, ax]: [number, number], [by, bx]: [number, number]) => ay < by || (ay === by && ax <= bx)

/**
 * `before`, the old view's list, with the blocks drawn again from their leaving copies (`back`, in the new view's order)
 * put in: each between the same two blocks both views draw as in the new view, and among what leaves there by where
 * it showed, keeping their own order. One that showed nothing goes after the one before it.
 */
export function withReturning(
  before: readonly GlideGapBlock<Element>[],
  back: readonly GlideGapBlock<Element>[],
  now: readonly GlideItem<Element>[],
): GlideGapBlock<Element>[] {
  if (!back.length) return [...before]
  const kept = new Set(before.filter(block => block.now).map(({key}) => key))
  // Which gap each returning block is in: how many blocks both views draw come before it in the new view.
  const gapOf = new Map<Element, number>()
  let seen = 0
  for (const {key} of now) {
    if (kept.has(key)) seen += 1
    else gapOf.set(key, seen)
  }
  const merged: GlideGapBlock<Element>[] = []
  let [gap, queue] = [0, [...back]]
  const flush = (upTo: number, limit?: [number, number]) => {
    let last: [number, number] | undefined
    while (queue.length) {
      const next = queue[0]
      if (!next || (gapOf.get(next.key) ?? 0) > upTo) break
      const start = startOn(next) ?? last
      if ((gapOf.get(next.key) ?? 0) === upTo && limit && start && !startsBefore(start, limit)) break
      merged.push(next)
      queue = queue.slice(1)
      last = start ?? last
    }
  }
  for (const block of before) {
    if (kept.has(block.key)) {
      flush(gap)
      gap += 1
    } else flush(gap, startOn(block))
    merged.push(block)
  }
  flush(Number.POSITIVE_INFINITY)
  return merged
}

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
 * Keeps what the last glide's moving clip hid of `element`, where both views draw it (`same`, `cuts`, a switch reversed
 * partway): it starts as much of it shown as was, and opens the rest as it goes (`Returning.cuts`).
 */
export function keepCut(element: Element, same: boolean, cuts: ReadonlyMap<Element, GlideCut>, returning: Returning): void {
  const cut = same ? cuts.get(element) : undefined
  if (cut) returning.cuts.set(element, cut)
}

/** Each copy still leaving (`leavers`) that has a place in its list's new gaps (`gaps`) leaves again (`leaveAgain`). */
export function leaveAllAgain(
  leavers: readonly StillLeaving[],
  gaps: ReadonlyMap<Element, GlideGapPlace>,
  duration: number,
  scale: {x: number; y: number},
): Animation[] {
  return leavers.flatMap(leaver => {
    const gap = gaps.get(leaver.copy)
    return gap ? leaveAgain(leaver, gap, duration, scale) : []
  })
}

/**
 * A copy still leaving (`leaver`) leaves again, with its list, in its new gap (`gap`), on this glide's clock (`duration`
 * ms): held where its last glide had it, it moves on from there (by `scale`, how much larger than its own px the page
 * is drawn) and shrinks out of its gap through its window, in its own px. Once it has left, its last glide lets it go.
 */
export function leaveAgain(leaver: StillLeaving, gap: GlideGapPlace, duration: number, scale: {x: number; y: number}): Animation[] {
  const {copy, box} = leaver
  const held = copy.getAnimations()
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
  for (const animation of [moving, window]) leavingAnimations.add(animation)
  void Promise.allSettled([moving.finished, window.finished]).then(() => {
    for (const animation of held) animation.cancel()
  })
  return [moving, window]
}
