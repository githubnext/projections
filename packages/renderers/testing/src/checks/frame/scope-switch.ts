// The check that a switch between the Changes scope and All moves the picture from one view to the other, rather than
// drawing the new view at once: every item both views draw in view passes through frames between where it was and
// where it goes.
import {limit, type Checks} from '../support.js'
import type {MotionFrame} from '../../types.js'
import {MS_PER_SECOND, motionBetween, motionJumpMs, motionLeastMovePx, namedItems, scopeLandingTimeoutMs} from '../../constants.js'
import {recordSwitch, scopeSwitches, switchable} from './switches.js'

type Box = readonly [number, number, number, number]

/** An item that jumped: its key, how far it went, CSS px, and how long it took, ms. */
export interface Jump {
  /** The item, by its recording key (`MotionFrame.items`). */
  item: string
  /** How far its corner moved, CSS px. */
  px: number
  /** How long it took to go from where it was to where it goes, ms: 0 when it was drawn back after arriving. */
  ms: number
}

const inView = (box: Box, viewport: {width: number; height: number}) =>
  box[0] + box[2] > 0 && box[0] < viewport.width && box[1] + box[3] > 0 && box[1] < viewport.height

/**
 * How an item crossed its path in a recording, as `[ms, share, frame, fading]` (its share of the way along its longer
 * axis, in the recording's frame `frame`, and whether it is drawn fading): in one step between two frames drawn within
 * `motionJumpMs` of each other (but for one drawn fading out where it was and fading back in where it goes, in no frame
 * between, which is drawn again, not moved), from where it was (`motionBetween.from` of
 * the way, or less) to where it goes (`motionBetween.to`, or more), the gap between them, ms; 0 when it is drawn where
 * it goes before a later frame draws it back where it was (the new view shown at rest for a frame before the move);
 * undefined when it moved through the frames between, or crossed only between frames too far apart to tell.
 */
function jumpMs(path: readonly (readonly [number, number, number, boolean])[]): number | undefined {
  let jumped: number | undefined
  let arrived = false
  for (const [index, [ms, share, frame, fading]] of path.entries()) {
    if (arrived && share <= motionBetween.from) return 0
    if (share >= motionBetween.to) arrived = true
    const previous = path[index - 1]
    // Faded out where it was and back in where it goes, drawn in no frame between: drawn again, not moved.
    const redrawn = previous !== undefined && frame - previous[2] > 1 && previous[3] && fading
    if (!previous || redrawn || previous[1] > motionBetween.from || share < motionBetween.to || ms - previous[0] > motionJumpMs) continue
    jumped ??= ms - previous[0]
  }
  return jumped
}

/**
 * The items a recorded view change (`frames`, its first drawn before the change and its last once it rests) moves
 * without moving through the frames between: each both ends draw, in `viewport` at either end, whose corner moves at
 * least `motionLeastMovePx`, and that goes from where it was to where it goes from one frame to the next (`jumpMs`), or
 * is drawn where it goes before a later frame draws it back. Frames too far apart to tell (a machine that paints few)
 * don't count, so a quick move drawn on a slow machine isn't read as a jump. Farthest first.
 */
export function jumpedItems(frames: readonly MotionFrame[], viewport: {width: number; height: number}): Jump[] {
  const first = frames[0]?.items ?? {}
  const last = frames.at(-1)?.items ?? {}
  const jumps: Jump[] = []
  for (const [item, was] of Object.entries(first)) {
    const now = last[item]
    if (!now || !(inView(was, viewport) || inView(now, viewport))) continue
    const [dx, dy] = [now[0] - was[0], now[1] - was[1]]
    if (Math.max(Math.abs(dx), Math.abs(dy)) < motionLeastMovePx) continue
    const axis = Math.abs(dx) >= Math.abs(dy) ? 0 : 1
    const path = frames.flatMap((frame, index) => {
      const box = frame.items[item]
      const fading = frame.fading?.includes(item) ?? false
      return box ? [[frame.ms, (box[axis] - was[axis]) / (now[axis] - was[axis]), index, fading] as const] : []
    })
    const ms = jumpMs(path)
    if (ms !== undefined) jumps.push({item, px: Math.round(Math.hypot(dx, dy)), ms: Math.round(ms)})
  }
  return jumps.toSorted((a, b) => b.px - a.px)
}

export const scopeSwitchChecks: Pick<Checks, 'scope-switch'> = {
  async 'scope-switch'(driver, subject, {modes}) {
    const filter = await switchable(driver, subject, modes)
    const failures: string[] = []
    for (const [where, to] of scopeSwitches) {
      const recording = await recordSwitch({...driver, filter}, to)
      if (!recording) {
        failures.push(
          `Switching ${where}, the renderer still draws the new scope busy after ${scopeLandingTimeoutMs / MS_PER_SECOND} s: the switch never lands, so it can't be read.`,
        )
        break
      }
      const jumps = jumpedItems(recording.frames, recording.viewport)
      if (!jumps.length) continue
      const items = jumps
        .slice(0, namedItems)
        .map(({item, px, ms}) => `${item} (${px} px ${ms ? `in ${ms} ms` : 'there and back'})`)
        .join(', ')
      failures.push(
        `Switching ${where}, ${jumps.length} ${jumps.length === 1 ? 'item jumps' : 'items jump'} to the new view's place in one frame rather than moving there: ${items}${jumps.length > namedItems ? ', …' : ''}. ` +
          "Lists folded with the kit (useFolds, DataTable, useMassFolds) glide on their own; a picture the renderer lays out itself moves with the kit's useScopeMorph or useViewMorph, and one that draws the new scope after the switch's render holds the glide until then with useScopeLanding.",
      )
      if (failures.length >= limit) break
    }
    return failures
  },
}
