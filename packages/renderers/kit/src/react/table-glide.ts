// Keep a table's horizontal scroll box around its rows while they glide to a new scope.
import {viewChangeAnimationId} from '@githubnext/projections-renderer-sdk/presentation'
import {glideKeyframes, viewChangeArrives} from '../constants.js'
import {glideMixes, type GlideBox, type GlideItem, type GlideStep} from '../scope-glide.js'
import {layoutSize} from './layout-size.js'

/** A DataTable's scroll box that the new view draws a different height, measured before the glide draws anything. */
export interface TableClip {
  /** The scroll box, which clips the rows down as well as across. */
  scroll: HTMLElement
  /** The frame around it, whose layout height later content is placed by. */
  frame: HTMLElement
  /** The scroll box's box in the old view, on screen. */
  was: GlideBox
  /** Its box in the new view, on screen. */
  now: GlideBox
  /** Its `height` in the new view, CSS px. */
  height: number
  /** How much larger than its layout it is drawn, down (a zoomed stage, say). */
  scale: number
  /** The frame's `height` in the new view. */
  frameHeight: string
  /** How tall it is drawn at each of the glide's frames (`glideMixes`), on screen. */
  heights: number[]
  /** How far above its bottom edge it clips its rows, on screen: its bottom border, and a scrollbar that takes room. */
  inset: number
}

/** How far above a box's bottom edge it clips what it holds, in its layout's px: its bottom border and scrollbar. */
function bottomInset(element: HTMLElement): number {
  const style = getComputedStyle(element)
  const [top, bottom] = [Number.parseFloat(style.borderTopWidth) || 0, Number.parseFloat(style.borderBottomWidth) || 0]
  const scrollbar = Math.max(0, element.offsetHeight - element.clientHeight - top - bottom)
  return bottom + scrollbar
}

/**
 * The tables among `items` whose scroll box is a different height in the new view, and how tall each is drawn at each
 * frame of a glide `duration` ms long: from its old height to its new one, on the view change clock, and never so
 * short that it cuts a row both views draw as the row glides (a row that wraps differently in the new view is taller,
 * yet starts where its shorter self was). Measure them before the glide animates anything: a cell drawn where it was
 * can overflow the box across and give it a scrollbar, and a height read then would include it.
 */
export function tableClips(items: readonly GlideItem<Element>[], duration: number): TableClip[] {
  const clips: TableClip[] = []
  const mixes = glideMixes(duration)
  for (const {key, was, now} of items) {
    if (!(key instanceof HTMLElement) || !key.classList.contains('pk-table-scroll') || !was) continue
    const frame = key.parentElement
    if (!frame?.classList.contains('pk-table-frame') || was.height === now.height) continue
    const layout = layoutSize(key).height
    const scale = layout > 0 ? now.height / layout : 1
    const height = Number.parseFloat(getComputedStyle(key).height)
    const inset = bottomInset(key) * scale
    const rows = items.filter(item => item.was && item.key.classList.contains('pk-table-row') && key.contains(item.key))
    const heights = mixes.map(mix => {
      const rest = 1 - mix
      const top = now.y + (was.y - now.y) * rest
      let least = now.height - (now.height - was.height) * rest
      for (const row of rows) {
        const bottom = row.now.y + row.now.height + ((row.was?.y ?? row.now.y) - row.now.y) * rest
        least = Math.max(least, bottom - top + inset)
      }
      return least
    })
    clips.push({scroll: key, frame, was, now, height, scale, frameHeight: getComputedStyle(frame).height, heights, inset})
  }
  return clips
}

/**
 * How far through the change (0 to 1) each row that arrives in a growing table may begin to show (`GlideStep.shows`):
 * not before the scroll box has grown over the whole row, above its scrollbar, at one of the frames its height is
 * written at, so no row fades in cut by the box's bottom. Only the rows that wait past `viewChangeArrives` are listed.
 */
export function tableReveals(
  clips: readonly TableClip[],
  items: readonly GlideItem<Element>[],
  steps: readonly GlideStep<Element>[],
  duration: number,
): Map<Element, number> {
  const reveals = new Map<Element, number>()
  const growing = clips.filter(({was, now}) => now.height > was.height)
  if (!growing.length) return reveals
  const boxes = new Map(items.map(item => [item.key, item.now]))
  const mixes = glideMixes(duration)
  for (const step of steps) {
    if (!step.arrives || step.opens) continue
    const clip = growing.find(({scroll}) => scroll !== step.key && scroll.contains(step.key))
    const box = boxes.get(step.key)
    if (!clip || !box) continue
    // How far below the box's top the row ends, and the first frame at which the box shows all of it.
    const bottom = box.y + box.height - clip.now.y
    const index = clip.heights.findIndex(height => height - clip.inset >= bottom)
    const shows = index < 0 ? 1 : (mixes[index] ?? 1)
    if (shows > viewChangeArrives) reveals.set(step.key, shows)
  }
  return reveals
}

/**
 * A DataTable's horizontal scroll box also clips vertically. Keep its bottom with the rows gliding to their new places,
 * shrinking or growing, even if a switch reverses partway (`TableClip.heights`). Hold the frame's final layout height
 * while it moves, so later content keeps its own glide, and keep a growing box, shorter than its rows until it lands,
 * from scrolling down: a vertical scrollbar would narrow the columns the rows were measured in. A shrinking box is never
 * shorter than its rows, so it keeps its own overflow (WebKit lays it out once without its scrollbar's room if that
 * changes).
 */
export function tableClipAnimations(clips: readonly TableClip[], duration: number): Animation[] {
  return clips.flatMap(({scroll, frame, was, now, height, scale, frameHeight, heights}) => {
    const timing = {duration, id: viewChangeAnimationId}
    const overflow = now.height > was.height ? {overflowY: 'hidden'} : {}
    return [
      frame.animate([{height: frameHeight}, {height: frameHeight}], timing),
      scroll.animate(
        heights.map((drawn, index) => ({
          offset: index / glideKeyframes,
          height: `${height + (drawn - now.height) / scale}px`,
          ...overflow,
        })),
        timing,
      ),
    ]
  })
}
