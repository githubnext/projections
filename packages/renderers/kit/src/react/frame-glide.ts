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

/** A kit frame whose box the glide eases from its old height to its new one, measured before anything is drawn. */
export interface FrameGlide {
  element: HTMLElement
  /** Its border box's height, in its own layout's px, at each of the glide's frames (`glideMixes`). */
  heights: number[]
  /** Its border box's height as the new view lays it out, in its own px. */
  height: number
  /** Its own `margin-block-end` in the new view, px. */
  margin: number
}

/**
 * The kit frames among `items` that clip what they hold and that the new view draws a different height, with how tall
 * each is drawn at each frame of a glide `duration` ms long: its bottom moves from where it was to where it goes as
 * what it holds does, on the same clock, so whatever sits inside it at both ends stays inside it throughout. A frame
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
    const heights = mixes.map(mix => (now.height + (was.height - now.height) * (1 - mix)) / scale)
    return [{element: key, heights, height, margin: Number.parseFloat(style.marginBlockEnd) || 0}]
  })
}

/**
 * Draws each frame (`frames`) at its eased height over `duration` ms, with its block-end margin taking up the
 * difference, so the room it takes in the page, and so where everything after it goes, stays as the new view lays it
 * out.
 */
export function frameGlideAnimations(frames: readonly FrameGlide[], duration: number): Animation[] {
  const timing = {duration, id: viewChangeAnimationId}
  return frames.map(({element, heights, height, margin}) =>
    element.animate(
      heights.map((drawn, index) => ({
        offset: index / glideKeyframes,
        boxSizing: 'border-box',
        height: `${drawn}px`,
        marginBlockEnd: `${margin + height - drawn}px`,
      })),
      timing,
    ),
  )
}
