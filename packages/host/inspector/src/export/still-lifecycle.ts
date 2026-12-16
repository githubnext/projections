// The lifecycle of a pull request artifact's still over the stage (`still.ts`): held while the view starts, then, once
// the renderer has drawn (or the hold runs out), a frame later so the drawing is on screen, faded out and removed.
import {after, defineMachine, emit, ignore} from '@githubnext/projections-machine'
import {stillFadeMs, stillHoldMs} from '../constants.js'

/**
 * Where the still is: held over the stage, waiting a frame for the drawing under it, fading into it, or gone. Each
 * happens once, in that order.
 */
export type StillState = {readonly kind: 'holding'} | {readonly kind: 'settling'} | {readonly kind: 'fading'} | {readonly kind: 'gone'}

/** What moves the still on. */
export type StillEvent =
  /** The stage's renderer has drawn, or won't: its status is no longer `loading`. */
  | {readonly type: 'drawn'}
  /** The still was held as long as it may be (`stillHoldMs`). */
  | {readonly type: 'held'}
  /** A frame has passed since it was let go, so the drawing is on screen. */
  | {readonly type: 'painted'}
  /** It has faded out (`stillFadeMs`). */
  | {readonly type: 'faded'}

/** What a step asks of the page: start the fade, or take the still away. */
export type StillEffect = {readonly type: 'fade'} | {readonly type: 'remove'}

/** What a state keeps running: placing the still on the stage and watching the renderer, or waiting for a frame. */
export type StillActivity = {readonly type: 'watch'; readonly key: 'watch'} | {readonly type: 'frame'; readonly key: 'frame'}

const letGo = (): StillState => ({kind: 'settling'})

export const stillMachine = defineMachine<StillState, StillEvent, StillEffect, StillActivity>()({
  states: {
    holding: {
      on: {drawn: letGo, held: letGo, painted: ignore, faded: ignore},
      activities: () => [{type: 'watch', key: 'watch'}, after('hold', stillHoldMs, {type: 'held'})],
    },
    settling: {
      on: {drawn: ignore, held: ignore, painted: () => emit({kind: 'fading'}, {type: 'fade'}), faded: ignore},
      activities: () => [{type: 'frame', key: 'frame'}],
    },
    fading: {
      on: {drawn: ignore, held: ignore, painted: ignore, faded: () => emit({kind: 'gone'}, {type: 'remove'})},
      activities: () => [after('fade', stillFadeMs, {type: 'faded'})],
    },
    gone: {on: {drawn: ignore, held: ignore, painted: ignore, faded: ignore}},
  },
})
