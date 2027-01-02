// The page glide's lists (react/scope-glide.ts): where each block only one view draws goes in the gap its neighbors
// leave it (`glideGaps`), read from what the old view's capture measured and the new view's blocks, and how it is
// clipped to the room it has.
import {glideGaps, type GlideAxis, type GlideGapBlock, type GlideGapInset, type GlideGapPlace} from '../glide-gaps.js'
import type {GlideBox, GlideItem} from '../scope-glide.js'
import {drawnScale} from './layout-size.js'
import {gapCrossOverflowPx} from '../constants/glide-gaps.js'
import {becameHidden, visibleHolder} from './glide-blocks.js'
import {shownOf, type GlideCut} from './glide-cuts.js'
import {withReturning} from './glide-returning.js'

/** What the old view's capture measured that a list's gaps need (`GlideCapture`). */
export interface GapCapture {
  boxes: ReadonlyMap<Element, GlideBox>
  parents: ReadonlyMap<Element, Element>
  children: ReadonlyMap<Element, readonly Element[]>
  attributes: ReadonlyMap<Element, readonly (readonly [name: string, value: string])[]>
  /** What a glide's moving clip hid of each block (`cutsUnder`): a switch reversed partway. */
  cuts?: ReadonlyMap<Element, GlideCut>
}

/** The blocks the old view drew with a box in `holder`, in order: through any between that draw none (`display: contents`). */
function oldBlocks(holder: Element, captured: GapCapture): Element[] {
  return (captured.children.get(holder) ?? []).flatMap(child => (captured.boxes.has(child) ? [child] : oldBlocks(child, captured)))
}

/** The nearest block `element` sat in that drew a box, or the page's root. */
function boxedHolder(element: Element, captured: GapCapture): Element | undefined {
  let holder = captured.parents.get(element)
  while (holder && !captured.boxes.has(holder) && captured.parents.has(holder)) holder = captured.parents.get(holder)
  return holder
}

/** Whether the old view drew `element` and the new one doesn't: removed, or hidden since. */
const departed = (element: Element, captured: GapCapture) => !element.isConnected || becameHidden(element, captured.attributes)

/**
 * Where each block only one view draws goes in its list (`glideGaps`), by element: each list is a block's blocks (the
 * page's, under `root`), in the old view's order from `captured` and in the new view's from `items` (the page's blocks
 * now, each with the block that carries it, `GlideItem.parent`). A block that moves itself (`own`) is no block of a list.
 * An item a glide was drawing leaving that the new view draws again (`returning`, what of it was hidden) is a block
 * both views draw, in the old view where its leaving copy showed.
 */
export function gapPlaces(
  root: Element,
  captured: GapCapture,
  items: readonly GlideItem<Element>[],
  returning: ReadonlyMap<Element, GlideCut> = new Map(),
): Map<Element, GlideGapPlace> {
  const byKey = new Map(items.map(item => [item.key, item]))
  const lists = new Map<Element | undefined, GlideItem<Element>[]>()
  for (const item of items) {
    // What sits in a block that arrives arrives with it, and what moves itself is no block of a list.
    const holder = item.parent === undefined ? undefined : byKey.get(item.parent)
    if (item.own || (holder && !holder.was)) continue
    const list = lists.get(item.parent) ?? []
    list.push(item)
    lists.set(item.parent, list)
  }
  // A block all of whose blocks left is a list too, with nothing in it now.
  for (const element of captured.boxes.keys()) {
    if (!departed(element, captured)) continue
    const holder = boxedHolder(element, captured)
    if (!holder || !visibleHolder(holder)) continue
    const parent = holder === root ? undefined : holder
    if (!lists.has(parent)) lists.set(parent, [])
  }
  const placed = new Map<Element, GlideGapPlace>()
  for (const [parent, now] of lists) {
    const before = oldBlocks(parent ?? root, captured).flatMap((element): GlideGapBlock<Element>[] => {
      const item = byKey.get(element)
      if (item?.was && !item.own && item.parent === parent) return [{key: element, was: item.was, now: item.now}]
      const was = captured.boxes.get(element)
      const cut = captured.cuts?.get(element)
      if (!item && was && departed(element, captured)) return [{key: element, was, ...(cut ? {shown: shownOf(was, cut)} : {})}]
      return []
    })
    const back = now.flatMap(item => {
      const cut = returning.get(item.key)
      return cut && item.was ? [{key: item.key, was: item.was, now: item.now, shown: shownOf(item.was, cut)}] : []
    })
    const listed = withReturning(before, back, now)
    const after = now.map(({key, was, now: box}) => ({key, was, now: box}))
    if (!listed.some(block => !block.now) && !after.some(block => !block.was)) continue
    const holder = parent === undefined ? undefined : byKey.get(parent)
    const edge = holder && {key: holder.key, was: holder.was, now: holder.now}
    for (const [key, place] of glideGaps(listed, after, edge)) placed.set(key, place)
  }
  return placed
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
 * Puts each block only one view draws in a list (`items`) in its gap (`gapPlaces`, `GlideItem.gap`), but for one with a
 * clip of its own, which keeps it and fades in where it goes instead. Returns every block's place, what leaves included.
 */
export function placeInGaps(
  root: Element,
  captured: GapCapture,
  items: readonly GlideItem<Element>[],
  returning: ReadonlyMap<Element, GlideCut>,
): Map<Element, GlideGapPlace> {
  const gaps = gapPlaces(root, captured, items, returning)
  for (const item of items) {
    const gap = item.was ? undefined : gaps.get(item.key)
    if (gap && getComputedStyle(item.key).clipPath === 'none') item.gap = gap
  }
  return gaps
}

/**
 * `element` arriving in its gap (`gap`) drawn whole, through a window as wide as the room its neighbors have opened, in
 * its own px, at each of its frames (`frames`, from `glideFrames`).
 */
export function gapWindow(
  element: Element,
  gap: GlideGapPlace,
  frames: readonly {offset: number; inset?: GlideGapInset}[],
  timing: KeyframeAnimationOptions,
): Animation {
  const scale = drawnScale(element.parentElement)
  const unit = gap.axis === 'y' ? scale.y : scale.x
  return element.animate(
    frames.map(({offset, inset = {start: 0, end: 0}}) => ({offset, clipPath: gapClip(gap.axis, inset, unit)})),
    timing,
  )
}
