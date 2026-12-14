import type {ProjectionController} from './types.js'
import {
  arrowKeyStep,
  keyProgressPrecision,
  maximumDurationMs,
  maximumPacedDurationMs,
  minimumDurationMs,
  minimumTravelMs,
  pageKeyStep,
  stepDurationMs,
} from '../constants.js'
export {stepDurationMs, minimumDurationMs} from '../constants.js'

/**
 * The default playback travel at 1× speed for a comparison with `steps`
 * steps (or step slots, when the renderer reports them with its step ends:
 * steps plus time a step spends reading what it removes): the renderer's
 * declared `pace.stepMs` per step (else 1500 ms), at
 * least 4.5 seconds and at most 20 seconds, or 60 seconds with a declared
 * pace. A definition's `presentation.durationMs` overrides it.
 */
export function defaultDuration(steps: number, stepMs?: number): number {
  return Math.min(
    stepMs !== undefined && stepMs !== 0 ? maximumPacedDurationMs : maximumDurationMs,
    Math.max(minimumDurationMs, Math.max(0, steps) * (stepMs ?? stepDurationMs)),
  )
}

/**
 * Playback travel at 1× speed, holds excluded: the host's `durationMs`, else
 * the definition's `presentation.durationMs`, else the renderer's declared
 * `pace.stepMs` per step, else the default (`defaultDuration`). Speed divides
 * it; holds (`stepHoldMs`, `endpointHoldMs`) are added on the timeline.
 */
export function playbackDuration({
  durationMs,
  presentationDurationMs,
  paceStepMs,
  steps,
}: {
  durationMs?: number | undefined
  presentationDurationMs?: number | undefined
  paceStepMs?: number | undefined
  steps: number
}): number {
  return Math.max(minimumTravelMs, durationMs ?? presentationDurationMs ?? defaultDuration(steps, paceStepMs))
}

/**
 * The slider position a key on a transition slider moves to (for `seek`), or
 * `undefined` for keys it doesn't handle: arrows step 1%, Page Up and Page Down
 * jump to the next or previous step (10% without steps), Home and End go to
 * the endpoints. Sliders show the exact position (`step="any"`), so the
 * keyboard needs explicit steps.
 */
export function progressForKey(
  key: string,
  controller: Pick<ProjectionController, 'position' | 'nextStep' | 'previousStep'>,
): number | undefined {
  const clamp = (value: number) => Math.round(Math.max(0, Math.min(1, value)) * keyProgressPrecision) / keyProgressPrecision
  const at = controller.position
  switch (key) {
    case 'ArrowRight':
    case 'ArrowUp':
      return clamp(at + arrowKeyStep)
    case 'ArrowLeft':
    case 'ArrowDown':
      return clamp(at - arrowKeyStep)
    case 'PageUp':
      return controller.nextStep ?? clamp(at + pageKeyStep)
    case 'PageDown':
      return controller.previousStep ?? clamp(at - pageKeyStep)
    case 'Home':
      return 0
    case 'End':
      return 1
    default:
      return undefined
  }
}
