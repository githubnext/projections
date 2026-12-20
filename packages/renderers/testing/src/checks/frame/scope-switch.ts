// The check that a switch between the Changes scope and All moves the picture from one view to the other, rather than
// drawing the new view at once: every item both views draw in view passes through frames between where it was and
// where it goes.
import {limit, type Checks} from '../support.js'
import type {MotionFrame} from '../../types.js'
import {
  MS_PER_SECOND,
  motionBetween,
  motionHopFloor,
  motionHopRatio,
  motionJumpMs,
  motionLabelHopPx,
  motionLeastMovePx,
  namedItems,
  scopeLandingTimeoutMs,
} from '../../constants.js'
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

/** A box's top left corner. */
const nearCorner = (box: Box): readonly [number, number] => [box[0], box[1]]
/** A box's bottom right corner. */
const farCorner = (box: Box): readonly [number, number] => [box[0] + box[2], box[1] + box[3]]

/**
 * How a corner of `item` crossed its path in a recording, from `was` to `now` (see `jumpMs`): how far it went, CSS px,
 * and how long it took, ms, if it jumped; undefined if it moved, or moved less than `motionLeastMovePx`.
 */
function cornerJump(
  frames: readonly MotionFrame[],
  item: string,
  was: readonly [number, number],
  now: readonly [number, number],
  corner: (box: Box) => readonly [number, number],
): {px: number; ms: number} | undefined {
  const [dx, dy] = [now[0] - was[0], now[1] - was[1]]
  if (Math.max(Math.abs(dx), Math.abs(dy)) < motionLeastMovePx) return undefined
  const axis = Math.abs(dx) >= Math.abs(dy) ? 0 : 1
  const path = frames.flatMap((frame, index) => {
    const box = frame.items[item]
    const fading = frame.fading?.includes(item) ?? false
    return box ? [[frame.ms, (corner(box)[axis] - was[axis]) / (now[axis] - was[axis]), index, fading] as const] : []
  })
  const ms = jumpMs(path)
  return ms === undefined ? undefined : {px: Math.round(Math.hypot(dx, dy)), ms: Math.round(ms)}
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
 * without moving through the frames between: each both ends draw, in `viewport` at either end, whose top left or bottom
 * right corner (so a box that grows or shrinks at once too) moves at least `motionLeastMovePx`, and that goes from where it was to where it goes from one frame to the next (`jumpMs`), or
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
    // Its near corner, and its far one: a box that grows or shrinks at once jumps as surely as one that moves.
    const jump = [nearCorner, farCorner].map(corner => cornerJump(frames, item, corner(was), corner(now), corner)).find(found => found)
    if (jump) jumps.push({item, ...jump})
  }
  return jumps.toSorted((a, b) => b.px - a.px)
}

/** A label that blinked in a recorded view change: its key, and how often it was hidden and shown again. */
export interface Blink {
  /** The label, by its key (`data-projections-label`). */
  label: string
  /** How many times it changed from shown to hidden or back, more than once. */
  changes: number
}

/**
 * The labels a recorded view change (`frames`) shows and hides more than once (`MotionFrame.labels`): one hidden for a
 * frame or two mid-move and shown again, or shown for a few frames and hidden again. A label may appear or leave once
 * as the move brings or takes its relationships, never blink. Most changes first.
 */
export function blinkingLabels(frames: readonly MotionFrame[]): Blink[] {
  const keys = new Set(frames.flatMap(frame => Object.keys(frame.labels ?? {})))
  const blinks: Blink[] = []
  for (const label of keys) {
    let changes = 0
    for (const [index, frame] of frames.entries()) {
      const previous = frames[index - 1]
      if (previous && label in (previous.labels ?? {}) !== label in (frame.labels ?? {})) changes++
    }
    if (changes > 1) blinks.push({label, changes})
  }
  return blinks.toSorted((a, b) => b.changes - a.changes)
}

/** A label that hopped in a recorded view change: its key, how far it went in one frame, CSS px, and when, ms. */
export interface Hop {
  label: string
  px: number
  ms: number
}

/**
 * The labels a recorded view change (`frames`) moves by a hop rather than with their arrows (`MotionFrame.labels`): in
 * one frame, within `motionJumpMs` of the last, at least `motionLabelHopPx` and `motionHopRatio` times as fast as in the
 * frames either side. The first hop of each, farthest first.
 */
export function hoppingLabels(frames: readonly MotionFrame[]): Hop[] {
  const keys = new Set(frames.flatMap(frame => Object.keys(frame.labels ?? {})))
  const hops: Hop[] = []
  for (const label of keys) {
    // Each step between two frames that both draw it: how far, how fast, and when.
    const steps = frames.slice(1).map((frame, index) => {
      const [a, b] = [frames[index]?.labels?.[label], frame.labels?.[label]]
      const ms = frame.ms - (frames[index]?.ms ?? frame.ms)
      const px = a && b ? Math.hypot(b[0] - a[0], b[1] - a[1]) : 0
      return {px, speed: px / Math.max(ms, 1), ms, at: frame.ms}
    })
    const hop = steps.find((step, index) => {
      const around = Math.max(steps[index - 1]?.speed ?? 0, steps[index + 1]?.speed ?? 0, motionHopFloor)
      return step.ms <= motionJumpMs && step.px >= motionLabelHopPx && step.speed >= motionHopRatio * around
    })
    if (hop) hops.push({label, px: Math.round(hop.px), ms: Math.round(hop.at)})
  }
  return hops.toSorted((a, b) => b.px - a.px)
}

/**
 * What a recorded switch draws badly, one line each: items that jump (`jumpedItems`), and labels that blink
 * (`blinkingLabels`) or hop (`hoppingLabels`).
 */
function switchLines(where: string, recording: {frames: readonly MotionFrame[]; viewport: {width: number; height: number}}): string[] {
  const lines: string[] = []
  const jumps = jumpedItems(recording.frames, recording.viewport)
  if (jumps.length) {
    const items = jumps
      .slice(0, namedItems)
      .map(({item, px, ms}) => `${item} (${px} px ${ms ? `in ${ms} ms` : 'there and back'})`)
      .join(', ')
    lines.push(
      `Switching ${where}, ${jumps.length} ${jumps.length === 1 ? 'item jumps' : 'items jump'} to the new view's place in one frame rather than moving there: ${items}${jumps.length > namedItems ? ', …' : ''}. ` +
        "Lists folded with the kit (useFolds, DataTable, useMassFolds) glide on their own; a picture the renderer lays out itself moves with the kit's useScopeMorph or useViewMorph, and one that draws the new scope after the switch's render holds the glide until then with useScopeLanding.",
    )
  }
  const blinks = blinkingLabels(recording.frames)
  if (blinks.length) {
    const labels = blinks
      .slice(0, namedItems)
      .map(({label, changes}) => `${label} (shown or hidden ${changes} times)`)
      .join(', ')
    lines.push(
      `Switching ${where}, ${blinks.length} ${blinks.length === 1 ? 'label blinks' : 'labels blink'}, hidden and shown again mid-move: ${labels}${blinks.length > namedItems ? ', …' : ''}. ` +
        "Settle each label once for the move, from both of its ends, as the kit's graph canvas does: one with room at both ends stays shown throughout, and one without at either end stays hidden.",
    )
  }
  const hops = hoppingLabels(recording.frames)
  if (hops.length) {
    const labels = hops
      .slice(0, namedItems)
      .map(({label, px, ms}) => `${label} (${px} px at ${ms} ms)`)
      .join(', ')
    lines.push(
      `Switching ${where}, ${hops.length} ${hops.length === 1 ? 'label hops' : 'labels hop'} along ${hops.length === 1 ? 'its arrow' : 'their arrows'} in one frame rather than travelling with ${hops.length === 1 ? 'it' : 'them'}: ${labels}${hops.length > namedItems ? ', …' : ''}. ` +
        "Carry each label's pill the same share of the way along its arrow through the move, from where it sat to where it lands, as the kit's graph canvas does.",
    )
  }
  return lines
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
      failures.push(...switchLines(where, recording))
      if (failures.length >= limit) break
    }
    return failures
  },
}
