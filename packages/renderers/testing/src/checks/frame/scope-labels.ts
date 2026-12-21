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

/** A step a label takes between two frames that both draw it: how far, CSS px, how fast, px per ms, and when, ms. */
interface LabelStep {
  px: number
  speed: number
  ms: number
  at: number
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
    const px = a && b ? Math.hypot(b[0] - a[0], b[1] - a[1]) : 0
    if (a && b && px < motionStillPx) {
      stalled += ms
      continue
    }
    const stopped = stalled > motionStallMs
    if (stopped) steps.push({px: 0, speed: 0, ms: stalled, at: frame.ms - ms})
    const timed = stopped ? ms : ms + stalled
    steps.push({px, speed: px / Math.max(timed, 1), ms, at: frame.ms})
    stalled = 0
  }
  return steps
}

/**
 * The labels a recorded view change (`frames`) moves by a hop rather than with their arrows (`MotionFrame.labels`): in
 * one frame, within `motionJumpMs` of the last, at least `motionLabelHopPx` and `motionHopRatio` times as fast as in the
 * steps either side (`labelSteps`). The first hop of each, farthest first.
 */
export function hoppingLabels(frames: readonly MotionFrame[]): Hop[] {
  const keys = new Set(frames.flatMap(frame => Object.keys(frame.labels ?? {})))
  const hops: Hop[] = []
  for (const label of keys) {
    const steps = labelSteps(frames, label)
    const hop = steps.find((step, index) => {
      const around = Math.max(steps[index - 1]?.speed ?? 0, steps[index + 1]?.speed ?? 0, motionHopFloor)
      return step.ms <= motionJumpMs && step.px >= motionLabelHopPx && step.speed >= motionHopRatio * around
    })
    if (hop) hops.push({label, px: Math.round(hop.px), ms: Math.round(hop.at)})
  }
  return hops.toSorted((a, b) => b.px - a.px)
}
