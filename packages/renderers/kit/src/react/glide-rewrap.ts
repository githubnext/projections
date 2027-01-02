// The blocks whose text a change of scope wraps differently (a column grown narrower, say): the page glide draws each
// again, as a redrawn route is, rather than moving the pieces of its text from one wrap to the other, which would draw
// them across each other and over text that can't move at all (an inline run's box takes no translate).
import {departureFrames, type GlideBox, type GlideItem} from '../scope-glide.js'
import {rewrapPresence, withTurn} from '../glide-cover.js'
import {viewChangeAnimationId} from '@githubnext/projections-renderer-sdk/presentation'
import type {Point} from '../edge-arrows.js'
import {glideLeastMovePx} from '../constants.js'
import {glideGhostLimit} from '../constants/glide-ghosts.js'
import {clipsItself, coverKeyframes, type Mover} from './glide-covers.js'
import {lineBox} from './layout-fit.js'
import {inkBoxes} from './glide-ink.js'

/** Whether two boxes, each against the block whose lines it is laid out in, differ: one of `sides` moved or resized. */
function shifted(
  was: GlideBox,
  wasIn: GlideBox,
  now: GlideBox,
  nowIn: GlideBox,
  sides: readonly ('x' | 'y' | 'width' | 'height')[],
): boolean {
  const against = (box: GlideBox, block: GlideBox) => ({x: box.x - block.x, y: box.y - block.y, width: box.width, height: box.height})
  const [before, after] = [against(was, wasIn), against(now, nowIn)]
  return sides.some(side => Math.abs(before[side] - after[side]) >= glideLeastMovePx)
}

/**
 * Where the lines of `element`'s own text (its text nodes, not what its child elements hold) fall in it, drawn at `box`:
 * each line's box, CSS px from the block's corner. None for a block holding no text of its own.
 */
export function textLines(element: Element, box: GlideBox): GlideBox[] {
  const range = element.ownerDocument.createRange()
  const laid: GlideBox[] = []
  for (const node of element.childNodes) {
    if (node.nodeType !== Node.TEXT_NODE || !node.textContent?.trim()) continue
    range.selectNodeContents(node)
    for (const {x, y, width, height} of range.getClientRects()) {
      if (width && height) laid.push({x: x - box.x, y: y - box.y, width, height})
    }
  }
  return laid
}

/** Whether two layouts of a block's text (`textLines`) differ: another count of lines, or one moved or resized. */
function relaid(was: readonly GlideBox[], now: readonly GlideBox[]): boolean {
  if (was.length !== now.length) return true
  const apart = (a: number, b: number) => Math.abs(a - b) >= glideLeastMovePx
  return was.some((line, index) => {
    const other = now[index]
    return !other || apart(line.x, other.x) || apart(line.y, other.y) || apart(line.width, other.width)
  })
}

/**
 * The blocks among a glide's `items` whose text the new view lays out on other lines: each block whose lines hold an
 * inline piece (a run of text, a token) both views draw that moved to another line, or changed size, against it; or,
 * for a run that can't move by itself (`display: inline`), that moved at all; and each block whose own text's lines
 * (`textLines`, as the old view laid them out in `laidOut`) fall elsewhere in it. The outermost of those nested in each
 * other only.
 */
export function rewrappedBlocks(items: readonly GlideItem<Element>[], laidOut: ReadonlyMap<Element, readonly GlideBox[]>): Element[] {
  const byKey = new Map(items.map(item => [item.key, item]))
  const blocks = new Set<Element>()
  for (const item of items) {
    if (!item.was || item.own || !(item.key instanceof HTMLElement)) continue
    const display = getComputedStyle(item.key).display
    if (!display.startsWith('inline')) {
      const before = laidOut.get(item.key)
      if (before && relaid(before, textLines(item.key, item.now))) blocks.add(item.key)
      continue
    }
    const lines = lineBox(item.key)
    const block = lines && byKey.get(lines)
    if (!block?.was || blocks.has(block.key)) continue
    const sides = display === 'inline' ? (['x', 'y', 'width', 'height'] as const) : (['y', 'width', 'height'] as const)
    if (shifted(item.was, block.was, item.now, block.now, sides)) blocks.add(block.key)
  }
  return [...blocks].filter(block => ![...blocks].some(other => other !== block && other.contains(block)))
}

/**
 * The redrawn `blocks`, up to `glideGhostLimit`, as many as a glide draws leaving, since each draws a copy of itself:
 * past it, those the page shows (`view`, CSS px) before or after (`items`) first. One past the limit glides as any
 * block does.
 */
export function rewrapsWithinLimit(
  blocks: readonly Element[],
  items: readonly GlideItem<Element>[],
  view: {width: number; height: number} | undefined,
): Element[] {
  if (blocks.length <= glideGhostLimit || !view) return blocks.slice(0, glideGhostLimit)
  const byKey = new Map(items.map(item => [item.key, item]))
  const shows = (box: GlideBox | undefined) =>
    box !== undefined && box.x < view.width && box.x + box.width > 0 && box.y < view.height && box.y + box.height > 0
  const seen = (block: Element) => shows(byKey.get(block)?.was) || shows(byKey.get(block)?.now)
  return [...blocks.filter(seen), ...blocks.filter(block => !seen(block))].slice(0, glideGhostLimit)
}

/**
 * `items` with what each redrawn block (`blocks`) holds carried with it, never moved within it: it starts as far from
 * where it goes as the block does, so the glide gives it no step of its own, and it is drawn again with the block.
 */
export function carriedWithin(items: readonly GlideItem<Element>[], blocks: readonly Element[]): GlideItem<Element>[] {
  if (!blocks.length) return [...items]
  const byKey = new Map(items.map(item => [item.key, item]))
  return items.map(item => {
    const block = blocks.find(each => each !== item.key && each.contains(item.key))
    const held = block && byKey.get(block)
    if (!held?.was) return item
    const was = {...item.now, x: item.now.x + held.was.x - held.now.x, y: item.now.y + held.was.y - held.now.y}
    return {...item, was, from: undefined}
  })
}

/**
 * The frames of a redrawn block's old wrap (`departureFrames`), carried from where the old view drew it (`was`) to where
 * the new one does (`into`) with the block, fading out before the block is drawn again (`rewrapPresence`).
 */
export function rewrapFrames(was: GlideBox, into: GlideBox | undefined, duration: number): ReturnType<typeof departureFrames> {
  const [x, y] = into ? [into.x - was.x, into.y - was.y] : [0, 0]
  const turn = (offset: number, mix: number) => ({offset, x: x * mix, y: y * mix, opacity: 0, mix})
  return withTurn(departureFrames(was, into, duration), turn).map(frame => ({...frame, opacity: rewrapPresence(frame.mix, true)}))
}

/**
 * The animations that draw each redrawn block (`blocks`, by its glide item in `planned`) again as the new view wraps
 * it: hidden while its old wrap is drawn leaving, then fading in (`rewrapPresence`) to its own opacity, over the glide's
 * frames (`mixes`, `duration` ms), and shown only where nothing moving past it covers it (`coverKeyframes`), as an
 * arrival is.
 */
export function rewrapAnimations(
  blocks: readonly Element[],
  planned: ReadonlyMap<Element, GlideItem<Element>>,
  movers: readonly Mover[],
  starts: ReadonlyMap<Element, Point>,
  mixes: readonly number[],
  duration: number,
): Animation[] {
  const timing = {duration, id: viewChangeAnimationId}
  const last = Math.max(1, mixes.length - 1)
  return blocks.flatMap(block => {
    const item = planned.get(block)
    if (!item) return []
    const own = Number(getComputedStyle(block).opacity)
    const frames = withTurn(
      mixes.map((mix, index) => ({offset: index / last, mix})),
      (offset, mix) => ({offset, mix}),
    )
    const fade = block.animate(
      frames.map(({offset, mix}) => ({offset, opacity: rewrapPresence(mix, false) * own})),
      timing,
    )
    const path = {box: item.now, offset: starts.get(block) ?? {x: 0, y: 0}}
    const nested = (element: Element) => element === block || element.contains(block) || block.contains(element)
    const clips = clipsItself(block) ? undefined : coverKeyframes(movers, path, mixes, true, nested)
    if (!clips) return [fade]
    return [fade, block.animate(clips, timing)]
  })
}

/**
 * The movers each redrawn block's new wrap (`blocks`, by its glide item in `planned`) adds: what it draws (`inkBoxes`),
 * on its path from where the glide starts it (`starts`), covering what it passes from the last of the glide's frames
 * (`mixes`) before it is drawn (`rewrapPresence`), so two redrawn blocks never draw their new wraps over each other.
 */
export function newWraps(
  blocks: readonly Element[],
  planned: ReadonlyMap<Element, GlideItem<Element>>,
  starts: ReadonlyMap<Element, Point>,
  mixes: readonly number[],
): Mover[] {
  const drawn = mixes.findIndex(mix => rewrapPresence(mix, false) > 0)
  if (drawn < 0) return []
  const since = mixes[Math.max(0, drawn - 1)] ?? 0
  const {ink} = inkBoxes(() => false)
  return blocks.flatMap(block => {
    const box = planned.has(block) ? ink(block) : undefined
    if (!box) return []
    return [{key: block, carrier: undefined, rigid: false, path: {box, offset: starts.get(block) ?? {x: 0, y: 0}, since}}]
  })
}

/** Where the new view puts each redrawn block (`blocks`, by its glide item in `planned`). */
export function redrawnAt(blocks: readonly Element[], planned: ReadonlyMap<Element, GlideItem<Element>>): Map<Element, GlideBox> {
  return new Map(
    blocks.flatMap(block => {
      const item = planned.get(block)
      return item ? [[block, item.now] as const] : []
    }),
  )
}

/**
 * How a block the old view drew at `was` is drawn leaving: a redrawn block's old wrap (one of `redrawn`, by where the
 * new view puts it) carried there with it and faded out before it is drawn again (`rewrapFrames`), the copy keeping
 * what clipped it where it was on it (`follows`, how far it goes); any other block closing into the fold that now
 * presents it (`folds`, by its `data-entity-id`), if any, else fading out where it was (`departureFrames`); with the
 * glide's own frames, evenly spaced in time, that what covers it runs on (`mixes`).
 */
export function leaving(
  element: Element,
  was: GlideBox,
  redrawn: ReadonlyMap<Element, GlideBox>,
  folds: ReadonlyMap<string, GlideBox>,
  duration: number,
): {
  into: GlideBox | undefined
  departure: ReturnType<typeof departureFrames>
  follows: {x: number; y: number} | undefined
  mixes: number[]
} {
  const now = redrawn.get(element)
  if (!now) {
    const id = element.getAttribute('data-entity-id')
    const fold = id === null ? undefined : folds.get(id)
    const departure = departureFrames(was, fold, duration)
    return {into: fold, departure, follows: undefined, mixes: departure.map(frame => frame.mix)}
  }
  // Its covers run on the glide's own frames, evenly spaced in time, not on the extra one its fade has at the turn.
  const mixes = departureFrames(was, now, duration).map(frame => frame.mix)
  return {into: now, departure: rewrapFrames(was, now, duration), follows: {x: now.x - was.x, y: now.y - was.y}, mixes}
}

/**
 * The movers a redrawn block's old wrap (drawn leaving, `leaving`) adds: each block of `redrawn` (by where the new view
 * puts it) as the old view drew it (`boxes`), carried to where it goes, covering what it passes until the first of its
 * frames over `duration` ms that no longer draws it (`rewrapFrames`).
 */
export function oldWraps(redrawn: ReadonlyMap<Element, GlideBox>, boxes: ReadonlyMap<Element, GlideBox>, duration: number): Mover[] {
  return [...redrawn].flatMap(([key, now]) => {
    const was = boxes.get(key)
    if (!was) return []
    const until = rewrapFrames(was, now, duration).find(frame => frame.opacity === 0)?.mix ?? 1
    const path = {box: {...was, x: now.x, y: now.y}, offset: {x: was.x - now.x, y: was.y - now.y}, until}
    return [{key, carrier: undefined, rigid: false, path}]
  })
}
