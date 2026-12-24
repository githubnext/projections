// Where in playback the snapshot page is, which a recording steps in place (`useSnapshotPlayback`).
import {useEffect, useState} from 'react'
import {maxPlaybackStepLength} from '../constants.js'
import type {SnapshotSettings} from './settings.js'

/**
 * The event `--frames` and `--apng` dispatch on the snapshot page's window to draw another sample of the playback
 * without opening the page again, its `detail` `{progress, direction, step}`: `progress` 0 to 1, `direction` `forward`
 * or `backward`, and `step` a name the recording gives this request. The document, its layout, the page's size, theme
 * and view stay as they are, and only the progress and direction the renderers draw change (they get them as a
 * `progress` message, as the Inspector's slider sends them). The page cancels the event (`preventDefault`) to say it
 * steps, and marks itself ready again for that step (`markSnapshot`'s `step`), so a capture never takes the mark of the
 * sample before.
 */
export const snapshotPlaybackEvent = 'projections-snapshot-playback'

/** The progress and direction the page draws, and the step of the recording that asked for them. */
export interface SnapshotPlayback {
  progress: SnapshotSettings['progress']
  direction: SnapshotSettings['direction']
  /** The recording's name for the request (`snapshotPlaybackEvent`); none for the query's own. */
  step?: string
}

/** The request a `snapshotPlaybackEvent`'s `detail` makes, or nothing when it isn't one. */
export function playbackRequest(detail: unknown): Required<SnapshotPlayback> | undefined {
  if (typeof detail !== 'object' || detail === null) return undefined
  const progress: unknown = Reflect.get(detail, 'progress')
  const direction: unknown = Reflect.get(detail, 'direction')
  const step: unknown = Reflect.get(detail, 'step')
  if (typeof progress !== 'number' || !Number.isFinite(progress) || progress < 0 || progress > 1) return undefined
  if (direction !== 'forward' && direction !== 'backward') return undefined
  if (typeof step !== 'string' || !step || step.length > maxPlaybackStepLength) return undefined
  return {progress, direction: direction === 'backward' ? -1 : 1, step}
}

/** Where the page is in playback: the query's `initial` progress and direction, until a `snapshotPlaybackEvent` steps it. */
export function useSnapshotPlayback(initial: Pick<SnapshotSettings, 'progress' | 'direction'>): SnapshotPlayback {
  const [playback, setPlayback] = useState<SnapshotPlayback>({progress: initial.progress, direction: initial.direction})
  useEffect(() => {
    const step = (event: Event) => {
      const request = playbackRequest(event instanceof CustomEvent ? event.detail : undefined)
      if (!request) return
      event.preventDefault()
      setPlayback(request)
    }
    addEventListener(snapshotPlaybackEvent, step)
    return () => removeEventListener(snapshotPlaybackEvent, step)
  }, [])
  return playback
}
