// The kit's own timing for a page glide's arrivals that wait for room (react/table-glide.ts): not part of its public
// API, so `index.ts` doesn't export it.
import {viewChangeMix} from './graph-canvas/view-change.js'
import {smoothstep} from './motion.js'
import {glideKeyframes} from './constants.js'

/**
 * How far through the change (0 to 1) each of a glide's `glideKeyframes` + 1 frames is, evenly spaced in time over
 * `duration` on the view change clock (`viewChangeMix`), the last exactly 1: as `glideFrames` writes them.
 */
export function glideMixes(duration: number): number[] {
  return Array.from({length: glideKeyframes + 1}, (_, index) =>
    index === glideKeyframes ? 1 : viewChangeMix((index / glideKeyframes) * duration, duration),
  )
}

/**
 * How present a block that arrives where it goes is, `mix` of the way through the change, when it may begin to show
 * only `shows` of the way (later than `arrivalPresence` lets it, as what clips it makes room for it): hidden until
 * then, then fading in to the end.
 */
export function waitingPresence(mix: number, shows: number): number {
  if (shows >= 1) return mix >= 1 ? 1 : 0
  return smoothstep(Math.min(1, Math.max(0, (mix - shows) / (1 - shows))))
}

/**
 * An arrival's frames (`glideFrames`, over `duration`) made to wait until `shows` of the way through the change,
 * fading in to its own `opacity`.
 */
export function waitingFrames<F extends {opacity: number}>(frames: readonly F[], duration: number, shows: number, opacity: number): F[] {
  const mixes = glideMixes(duration)
  return frames.map((frame, index) => ({...frame, opacity: waitingPresence(mixes[index] ?? 1, shows) * opacity}))
}
