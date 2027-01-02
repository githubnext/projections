// How labels move in a recorded switch between the Changes scope and All, for the `scope-switch` check: a label that
// blinks, hidden and shown again mid-move, or hops along its arrow rather than travelling with it.
import type {MotionFrame} from '../../types.js'
import {motionHopFloor, motionHopRatio, motionJumpMs, motionLabelHopPx, motionStallMs, motionStillPx} from '../../constants.js'

/** A label that blinked in a recorded view change: its key, and how often it was hidden and shown again. */
export interface Blink {
  /** The label, by its key (`data-projections-label`). */
  label: string
  /** How many times it changed from shown to hidden or back, more than once. */
  changes: number
}

const shown = (frame: MotionFrame | undefined, label: string) => label in (frame?.labels ?? {})
const fadingIn = (frame: MotionFrame | undefined, label: string) => frame?.fadingLabels?.includes(label) ?? false

/**
 * Whether `label` is hidden in frames `from` to `to` of a recording having faded out before them and fading back in
 * after: drawn again with its relationship (a route redrawn on its new course), not blinking.
 */
const redrawn = (frames: readonly MotionFrame[], label: string, from: number, to: number) =>
  fadingIn(frames[from - 1], label) && fadingIn(frames[to + 1], label)

/**
 * The labels a recorded view change (`frames`) shows and hides more than once (`MotionFrame.labels`): one hidden for a
 * frame or two mid-move and shown again, or shown for a few frames and hidden again. A label may appear or leave once
 * as the move brings or takes its relationships, and fade out and back in as one is drawn again (`redrawn`), never
 * blink. Most changes first.
 */
export function blinkingLabels(frames: readonly MotionFrame[]): Blink[] {
  const keys = new Set(frames.flatMap(frame => Object.keys(frame.labels ?? {})))
  const blinks: Blink[] = []
  for (const label of keys) {
    let changes = 0
    let hiddenFrom: number | undefined
    for (const [index, frame] of frames.entries()) {
      if (index === 0 || shown(frames[index - 1], label) === shown(frame, label)) continue
      if (!shown(frame, label)) {
        hiddenFrom = index
        changes++
        continue
      }
      // Shown again after a hidden run between fading frames: a redraw, which takes back the change that hid it.
      changes += hiddenFrom !== undefined && redrawn(frames, label, hiddenFrom, index - 1) ? -1 : 1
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

/** A step a label takes between two frames that both draw it: how far, CSS px, how fast, px per ms, and when, ms. */
interface LabelStep {
  px: number
  speed: number
  ms: number
  at: number
  /** The recording's frame it ends in. */
  frame: number
}

/**
 * The steps `label` moves in a recording (`MotionFrame.labels`), between frames that draw it, leaving out those it
 * stays put. A step after it stalled for at most `motionStallMs` (frames a busy machine drew late) is timed from where it
 * last moved, so catching up isn't read as a hop; one after it stood still longer is timed from its last frame, and the
 * step before it is taken as still (`motionHopFloor`).
 */
function labelSteps(frames: readonly MotionFrame[], label: string): LabelStep[] {
  const steps: LabelStep[] = []
  let stalled = 0
  for (const [index, frame] of frames.slice(1).entries()) {
    const [a, b] = [frames[index]?.labels?.[label], frame.labels?.[label]]
    const ms = frame.ms - (frames[index]?.ms ?? frame.ms)
    // Its centre: a pill that grows or shrinks where it is hasn't moved.
    const px = a && b ? Math.hypot(b[0] + b[2] / 2 - a[0] - a[2] / 2, b[1] + b[3] / 2 - a[1] - a[3] / 2) : 0
    if (a && b && px < motionStillPx) {
      stalled += ms
      continue
    }
    const stopped = stalled > motionStallMs
    if (stopped) steps.push({px: 0, speed: 0, ms: stalled, at: frame.ms - ms, frame: index})
    const timed = stopped ? ms : ms + stalled
    steps.push({px, speed: px / Math.max(timed, 1), ms, at: frame.ms, frame: index + 1})
    stalled = 0
  }
  return steps
}

/** How fast an item's top left corner moves into frame `index` of a recording, px per ms; 0 where either frame lacks it. */
function itemSpeed(frames: readonly MotionFrame[], item: string, index: number): number {
  const [previous, frame] = [frames[index - 1], frames[index]]
  const [a, b] = [previous?.items[item], frame?.items[item]]
  if (!a || !b || !previous || !frame) return 0
  return Math.hypot(b[0] - a[0], b[1] - a[1]) / Math.max(frame.ms - previous.ms, 1)
}

/**
 * How much faster than in the frames either side the picture moves into each frame of a recording, by frame: the
 * median, over the items moving then, of each one's speed against the faster of its speeds either side. About 1 where
 * the picture moves at an even pace; more where a busy machine drew two frames' travel in one, carrying every label and
 * card alike, which is no label's hop.
 */
function framePace(frames: readonly MotionFrame[]): number[] {
  const least = motionStillPx / motionJumpMs
  return frames.map((frame, index) => {
    const ratios = Object.keys(frame.items).flatMap(item => {
      const speed = itemSpeed(frames, item, index)
      const around = Math.max(itemSpeed(frames, item, index - 1), itemSpeed(frames, item, index + 1))
      return speed >= least && around >= least ? [speed / around] : []
    })
    return ratios.length ? (ratios.toSorted((a, b) => a - b)[Math.floor(ratios.length / 2)] ?? 1) : 1
  })
}

/** The center of a box (`[x, y, width, height]`). */
const center = (box: readonly number[]): [number, number] => [(box[0] ?? 0) + (box[2] ?? 0) / 2, (box[1] ?? 0) + (box[3] ?? 0) / 2]

/** How far the center of the box `get` reads moves into frame `index`, as [x, y]; undefined where either frame lacks it. */
function shift(
  frames: readonly MotionFrame[],
  index: number,
  get: (frame: MotionFrame) => readonly number[] | undefined,
): [number, number] | undefined {
  const [before, after] = [frames[index - 1], frames[index]]
  const [a, b] = [before && get(before), after && get(after)]
  if (!a || !b) return undefined
  const [[ax, ay], [bx, by]] = [center(a), center(b)]
  return [bx - ax, by - ay]
}

/** `end` with its percent-encoding undone, or undefined where it isn't a valid encoding: a label's key need only be stable. */
function decoded(end: string): string | undefined {
  try {
    return decodeURIComponent(end)
  } catch {
    return undefined
  }
}

/**
 * How far `label`'s arrow moves into frame `index`, as [x, y]: its route, the item whose key lists the label's
 * (`kind:from:to`, the routes of links drawn as one listed with spaces between), or else, where that isn't drawn in
 * both frames, the middle of the two cards it joins, named in the key by their encoded ids. Undefined where the
 * recording draws neither, or the key names no ends it can decode.
 */
function arrowShift(frames: readonly MotionFrame[], label: string, index: number): [number, number] | undefined {
  const route = Object.keys(frames[index]?.items ?? {}).find(item => item.split(' ').includes(label))
  const routed = route === undefined ? undefined : shift(frames, index, frame => frame.items[route])
  if (routed) return routed
  const [, from, to] = label.split(':')
  const endShift = (end: string | undefined) => {
    const id = end === undefined ? undefined : decoded(end)
    return id === undefined ? undefined : shift(frames, index, frame => frame.items[id])
  }
  const [a, b] = [endShift(from), endShift(to)]
  if (!a || !b) return undefined
  return [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2]
}

/**
 * Whether `label` moves into frame `index` with its arrow (`arrowShift`): where it lands, against where the arrow
 * carries it, is less than `motionLabelHopPx` away. A busy machine can start a move late and draw its first frames
 * quickly, so a label carried by an arrow that moves faster than the rest of the picture isn't read as a hop.
 */
function carried(frames: readonly MotionFrame[], label: string, index: number): boolean {
  const moved = shift(frames, index, frame => frame.labels?.[label])
  const arrow = arrowShift(frames, label, index)
  if (!moved || !arrow) return false
  return Math.hypot(moved[0] - arrow[0], moved[1] - arrow[1]) < motionLabelHopPx
}

/**
 * The labels a recorded view change (`frames`) moves by a hop rather than with their arrows (`MotionFrame.labels`): in
 * one frame, within `motionJumpMs` of the last, at least `motionLabelHopPx` and `motionHopRatio` times as fast as in the
 * steps either side (`labelSteps`), as much more than the picture around it moves then (`framePace`), and away from
 * where its own arrow carries it (`carried`). The first hop of each, farthest first.
 */
export function hoppingLabels(frames: readonly MotionFrame[]): Hop[] {
  const keys = new Set(frames.flatMap(frame => Object.keys(frame.labels ?? {})))
  const hops: Hop[] = []
  const pace = keys.size ? framePace(frames) : []
  for (const label of keys) {
    const steps = labelSteps(frames, label)
    const hop = steps.find((step, index) => {
      const around = Math.max(steps[index - 1]?.speed ?? 0, steps[index + 1]?.speed ?? 0, motionHopFloor)
      const picture = Math.max(pace[step.frame] ?? 1, 1)
      return (
        step.ms <= motionJumpMs &&
        step.px >= motionLabelHopPx &&
        step.speed >= motionHopRatio * around * picture &&
        !carried(frames, label, step.frame)
      )
    })
    if (hop) hops.push({label, px: Math.round(hop.px), ms: Math.round(hop.at)})
  }
  return hops.toSorted((a, b) => b.px - a.px)
}
