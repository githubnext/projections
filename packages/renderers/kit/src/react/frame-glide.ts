// The kit frames (`Group`, `Frame`) that clip what they hold and that a change of scope draws a different height: the
// page glide eases each one's box from its old height to its new one as what it holds glides, rather than drawing the
// new height from the first frame, which would cut off the rows still on their way (a list scrolled to its end that
// the new scope shortens, whose rows start below the frame's new bottom).
import {viewChangeAnimationId} from '@githubnext/projections-renderer-sdk/presentation'
import {glideKeyframes, glideLeastMovePx} from '../constants.js'
import {glideMixes} from '../glide-reveal.js'
import type {GlideItem} from '../scope-glide.js'
import {layoutSize} from './layout-size.js'
import type {TableClip} from './table-glide.js'
import {frameGlideSteadyPx} from '../constants/glide-cover.js'

/** A kit frame whose box the glide eases from its old height to its new one, measured before anything is drawn. */
export interface FrameGlide {
  element: HTMLElement
  /** Its border box's height, in its own layout's px, at each of the glide's frames (`glideMixes`). */
  heights: number[]
  /** Its `margin-block-end` at each of those frames: what keeps where everything after it goes. */
  margins: number[]
}

/** The margin two adjoining margins collapse to: the larger positive one plus the more negative one. */
const collapsed = (a: number, b: number) => Math.max(a, b, 0) + Math.min(a, b, 0)

/** The end margin that, collapsed with the next block's start margin (`next`, if it adjoins), leaves `gap` between them. */
function marginFor(gap: number, next: number | undefined): number {
  if (next === undefined) return gap
  else if (next >= 0 && gap < next) return gap - next
  else if (next < 0 && gap >= next) return gap - next
  else return gap
}

/** The next block after `element` in the flow it sits in, unless the two lay out side by side (a flex or grid parent). */
function adjoining(element: Element): {next: Element | undefined; collapses: boolean} {
  const parent = element.parentElement
  const display = parent ? getComputedStyle(parent).display : 'block'
  const collapses = ['block', 'flow-root', 'list-item'].includes(display)
  let next = element.nextElementSibling
  while (next && ['none', 'contents'].includes(getComputedStyle(next).display)) next = next.nextElementSibling
  return {next: next ?? undefined, collapses}
}

/**
 * What a frame's own height could move: each block in it the glide measured (`held`), a footer nested in it included,
 * and the first block after it or after what holds it. With nothing after it, the page only reaches further while it
 * is drawn taller, which moves nothing.
 */
function witnesses(element: Element, held: readonly Element[]): () => number[] {
  const after: Element[] = []
  for (let at: Element | null = element; at; at = at.parentElement) {
    const {next} = adjoining(at)
    if (next) {
      after.push(next)
      break
    }
  }
  return () => [...held, ...after].map(each => each.getBoundingClientRect().top)
}

/**
 * Whether drawing `element` `height` px tall with `margin` as its end margin moves nothing it holds (`held`) or anything after
 * it (a footer its frame's flex layout keeps at its foot would move, as would what follows a margin that collapses some
 * other way): tried, measured and undone at once.
 */
function holdsStill(element: HTMLElement, held: readonly Element[], height: number, margin: number): boolean {
  const read = witnesses(element, held)
  const before = read()
  const {style} = element
  const kept = [style.height, style.boxSizing, style.marginBlockEnd] as const
  Object.assign(style, {height: `${height}px`, boxSizing: 'border-box', marginBlockEnd: `${margin}px`})
  const during = read()
  ;[style.height, style.boxSizing, style.marginBlockEnd] = kept
  return before.every((top, index) => Math.abs(top - (during[index] ?? top)) <= frameGlideSteadyPx)
}

/**
 * The kit frames among `items` that clip what they hold and that the new view draws a different height, with how tall
 * each is drawn at each frame of a glide `duration` ms long: its bottom moves from where it was to where it goes as
 * what it holds does, on the same clock, so whatever sits inside it at both ends stays inside it throughout. Its end
 * margin takes up the difference, collapsed as the page collapses it, so where everything after it goes stays as the
 * new view lays it out; a frame whose height would move what it holds or what follows it is left as it is. A frame
 * around a table that eases its own box (`tables`) is left to that.
 */
export function frameGlides(items: readonly GlideItem<Element>[], tables: readonly TableClip[], duration: number): FrameGlide[] {
  const handled = new Set<Element>(tables.flatMap(table => [table.frame, ...table.holders.map(holder => holder.element)]))
  const mixes = glideMixes(duration)
  return items.flatMap(({key, was, now}): FrameGlide[] => {
    if (!(key instanceof HTMLElement) || !was || handled.has(key) || !key.matches('.pk-group, .pk-frame')) return []
    if (Math.abs(was.height - now.height) < glideLeastMovePx) return []
    const style = getComputedStyle(key)
    if (style.overflowY === 'visible' && style.clipPath === 'none') return []
    const height = layoutSize(key).height
    if (!height || !now.height) return []
    // How much larger than its layout it is drawn (a zoomed stage, say).
    const scale = now.height / height
    const own = Number.parseFloat(style.marginBlockEnd) || 0
    const {next, collapses} = adjoining(key)
    const start = next && collapses ? Number.parseFloat(getComputedStyle(next).marginBlockStart) || 0 : undefined
    const gap = start === undefined ? own : collapsed(own, start)
    const heights = mixes.map(mix => (now.height + (was.height - now.height) * (1 - mix)) / scale)
    const margins = heights.map(drawn => marginFor(gap - (drawn - height), start))
    const held = items.flatMap(item => (item.key !== key && key.contains(item.key) ? [item.key] : []))
    if (!holdsStill(key, held, heights[0] ?? height, margins[0] ?? own)) return []
    return [{element: key, heights, margins}]
  })
}

/** Draws each frame (`frames`) at its eased height, with its eased end margin, over `duration` ms. */
export function frameGlideAnimations(frames: readonly FrameGlide[], duration: number): Animation[] {
  const timing = {duration, id: viewChangeAnimationId}
  return frames.map(({element, heights, margins}) =>
    element.animate(
      heights.map((drawn, index) => ({
        offset: index / glideKeyframes,
        boxSizing: 'border-box',
        height: `${drawn}px`,
        marginBlockEnd: `${margins[index] ?? 0}px`,
      })),
      timing,
    ),
  )
}
