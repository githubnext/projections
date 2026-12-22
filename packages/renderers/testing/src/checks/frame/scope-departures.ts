// What leaves in a recorded switch between the Changes scope and All, for the `scope-switch` check: an item the old view
// drew in view that is drawn no more from one frame to the next while wholly present, rather than fading out.
import type {MotionFrame} from '../../types.js'
import {motionJumpMs} from '../../constants.js'

type Box = readonly [number, number, number, number]

/** An item that vanished in a recorded view change: its key, and when it was last drawn, ms. */
export interface Vanish {
  /** The item, by its recording key (`MotionFrame.items`). */
  item: string
  /** When it was last drawn, ms from the recording's start. */
  ms: number
}

/** The item a recording key draws: the entity a named drawing is of, else the key without its repeat (`#1`). */
const entityOf = (frame: MotionFrame, key: string) => frame.drawings?.[key] ?? key.replace(/#\d+$/u, '')

/** Whether `next` draws the item `key` draws another way than `drawn` did: a drawing of it `drawn` hadn't. */
const redrawn = (drawn: MotionFrame, next: MotionFrame, key: string) => {
  const entity = entityOf(drawn, key)
  return Object.keys(next.items).some(other => other !== key && !(other in drawn.items) && entityOf(next, other) === entity)
}

const inView = (box: Box, viewport: {width: number; height: number}) =>
  box[0] + box[2] > 0 && box[0] < viewport.width && box[1] + box[3] > 0 && box[1] < viewport.height

/**
 * The items a recorded view change (`frames`, its first drawn before the change and its last once it rests) takes away
 * at once: each the first frame draws and the last doesn't, last drawn in `viewport` wholly present (not `fading`), in
 * a frame within `motionJumpMs` of the next, which draws it no more. One that fades out first, or leaves the view, or
 * that the next frame draws another way (`redrawn`: a link between other rows of the same relationship) or still draws
 * without naming it (`MotionFrame.unnamed`: a key marker kept, no longer its constraint), or is last
 * drawn in a frame too far from the next to tell (a machine that paints few), doesn't count. Earliest first.
 */
export function vanishedItems(frames: readonly MotionFrame[], viewport: {width: number; height: number}): Vanish[] {
  const first = frames[0]?.items ?? {}
  const last = frames.at(-1)?.items ?? {}
  const vanished: Vanish[] = []
  for (const item of Object.keys(first)) {
    if (item in last) continue
    const index = frames.findLastIndex(frame => item in frame.items)
    const [drawn, next] = [frames[index], frames[index + 1]]
    const box = drawn?.items[item]
    if (!drawn || !next || !box || !inView(box, viewport) || drawn.fading?.includes(item)) continue
    if (redrawn(drawn, next, item) || next.unnamed?.includes(item)) continue
    if (next.ms - drawn.ms <= motionJumpMs) vanished.push({item, ms: Math.round(drawn.ms)})
  }
  return vanished.toSorted((a, b) => a.ms - b.ms)
}
