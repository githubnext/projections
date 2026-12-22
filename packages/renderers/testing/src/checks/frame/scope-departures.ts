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

/** The drawings `next` makes of the item `key` draws that `drawn` hadn't: the item drawn another way. */
const redrawsOf = (drawn: MotionFrame, next: MotionFrame, key: string) => {
  const entity = entityOf(drawn, key)
  return Object.keys(next.items).filter(other => other !== key && !(other in drawn.items) && entityOf(next, other) === entity)
}

interface Viewport {
  width: number
  height: number
}

const inView = (box: Box, viewport: Viewport) =>
  box[0] + box[2] > 0 && box[0] < viewport.width && box[1] + box[3] > 0 && box[1] < viewport.height

/**
 * The items a recorded view change (`frames`, its first drawn before the change and its last once it rests) takes away
 * at once: each the first frame draws and the last doesn't, last drawn in `viewport` wholly present (not `fading`), in
 * a frame within `motionJumpMs` of the next, which draws it no more. One that fades out first, or leaves the view, or
 * that the next frame draws another way (`redrawsOf`: a link between other rows of the same relationship, followed
 * until it goes in turn) or still draws
 * without naming it (`MotionFrame.unnamed`: a key marker kept, no longer its constraint), or is last
 * drawn in a frame too far from the next to tell (a machine that paints few), doesn't count. Earliest first.
 */
export function vanishedItems(frames: readonly MotionFrame[], viewport: Viewport): Vanish[] {
  const vanished: Vanish[] = []
  for (const item of Object.keys(frames[0]?.items ?? {})) {
    const ms = vanishesAt(frames, viewport, item, new Set([item]))
    if (ms !== undefined) vanished.push({item, ms})
  }
  return vanished.toSorted((a, b) => a.ms - b.ms)
}

/**
 * When the drawing `key` is last drawn whole before vanishing at once, ms; undefined if it is drawn to the end, or
 * fades, leaves the view or is drawn on unnamed before it goes. One the next frame draws another way (`redrawsOf`) is
 * followed through each of those drawings (`seen`, those followed), so the item vanishes if any of them does.
 */
function vanishesAt(frames: readonly MotionFrame[], viewport: Viewport, key: string, seen: Set<string>): number | undefined {
  const index = frames.findLastIndex(frame => key in frame.items)
  const [drawn, next] = [frames[index], frames[index + 1]]
  const box = drawn?.items[key]
  if (!drawn || !next || !box || !inView(box, viewport) || drawn.fading?.includes(key) || next.unnamed?.includes(key)) {
    return undefined
  }
  const redraws = redrawsOf(drawn, next, key).filter(other => !seen.has(other))
  if (redraws.length) {
    for (const other of redraws) seen.add(other)
    return redraws.map(other => vanishesAt(frames, viewport, other, seen)).find(ms => ms !== undefined)
  }
  if (next.ms - drawn.ms > motionJumpMs) return undefined
  return Math.round(drawn.ms)
}
