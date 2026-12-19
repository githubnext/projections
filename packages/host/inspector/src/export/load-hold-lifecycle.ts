// The lifecycle of an exported page's load hold (`load-hold.ts`): the page's `load` event waits while the view starts,
// and is let go once the view has drawn or failed, or the hold runs out, whichever comes first.
import {after, defineMachine, emit, ignore} from '@githubnext/projections-machine'
import {loadHoldMs} from '../constants.js'

/** Whether the page's `load` event is held, or has been let go. Each happens once, in that order. */
export type LoadHoldState = {readonly kind: 'holding'} | {readonly kind: 'released'}

/** What lets the hold go. */
export type LoadHoldEvent =
  /** The view has drawn, or won't: its renderer status is no longer `loading`, or the page couldn't start. */
  | {readonly type: 'settled'}
  /** The hold was kept as long as it may be (`loadHoldMs`). */
  | {readonly type: 'held'}

/** What a step asks of the page: let its `load` event fire. */
export interface LoadHoldEffect {
  readonly type: 'release'
}

/** What the hold keeps running: watching the view for its first drawing. */
export interface LoadHoldActivity {
  readonly type: 'watch'
  readonly key: 'watch'
}

const release = () => emit({kind: 'released'} as const, {type: 'release'} as const)

export const loadHoldMachine = defineMachine<LoadHoldState, LoadHoldEvent, LoadHoldEffect, LoadHoldActivity>()({
  states: {
    holding: {
      on: {settled: release, held: release},
      activities: () => [{type: 'watch', key: 'watch'}, after('hold', loadHoldMs, {type: 'held'})],
    },
    released: {on: {settled: ignore, held: ignore}},
  },
})
