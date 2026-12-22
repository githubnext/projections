// The lifecycle of a pull request artifact's loading indicator (`loading.ts`): shown from the page's first paint, then,
// once the renderer has drawn (or won't), faded out and removed; or, when the page couldn't start, turned into its
// failure, which stays.
import {after, defineMachine, emit, ignore} from '@githubnext/projections-machine'
import {loadingFadeMs} from '../constants.js'

/** Where the indicator is: showing, fading out, gone, or saying the page failed. Each happens at most once. */
export type LoadingState = {readonly kind: 'showing'} | {readonly kind: 'leaving'} | {readonly kind: 'gone'} | {readonly kind: 'failed'}

/** What moves the indicator on. */
export type LoadingEvent =
  /** The stage's renderer has drawn, or won't: its status is no longer `loading`, or the view showed its own failure. */
  | {readonly type: 'drawn'}
  /** It has faded out (`loadingFadeMs`). */
  | {readonly type: 'faded'}
  /** The page couldn't start, for `message`. */
  | {readonly type: 'failed'; readonly message: string}

/** What a step asks of the page: start the fade, take the indicator away, or say why the page couldn't start. */
export type LoadingEffect = {readonly type: 'fade'} | {readonly type: 'remove'} | {readonly type: 'fail'; readonly message: string}

/** What a state keeps running: watching the view for its first drawing. */
export interface LoadingActivity {
  readonly type: 'watch'
  readonly key: 'watch'
}

export const loadingMachine = defineMachine<LoadingState, LoadingEvent, LoadingEffect, LoadingActivity>()({
  states: {
    showing: {
      on: {
        drawn: () => emit({kind: 'leaving'} as const, {type: 'fade'} as const),
        faded: ignore,
        failed: (_state, event) => emit({kind: 'failed'} as const, {type: 'fail', message: event.message} as const),
      },
      activities: () => [{type: 'watch', key: 'watch'}],
    },
    leaving: {
      on: {drawn: ignore, faded: () => emit({kind: 'gone'} as const, {type: 'remove'} as const), failed: ignore},
      activities: () => [after('fade', loadingFadeMs, {type: 'faded'})],
    },
    gone: {on: {drawn: ignore, faded: ignore, failed: ignore}},
    failed: {on: {drawn: ignore, faded: ignore, failed: ignore}},
  },
})
