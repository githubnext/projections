// Whether a graph's move is waiting for the scope it heads to to be laid out again (`useViewChange`): a layout asked for
// mid-move moves on from the frame drawn whenever it lands, before or after the move does.
import {defineMachine, ignore} from '@githubnext/projections-machine'
import type {GraphTransition} from '../../graph-transition.js'

/**
 * Where a move stands with its scope's layouts. `resting`: no move, or none that a newer layout was asked for during.
 * `moving`: a move to the layout `to` is under way. `awaiting`: a newer layout of `to`'s scope (its cards measured again,
 * say) was asked for while the move to `to` was under way, and hasn't landed; the move may have landed meanwhile.
 */
export type RelayoutWait =
  | {readonly kind: 'resting'}
  | {readonly kind: 'moving'; readonly to: GraphTransition}
  | {readonly kind: 'awaiting'; readonly to: GraphTransition}

/** What moves it on. */
export type RelayoutWaitEvent =
  /** A move to the layout `to` is under way. */
  | {readonly type: 'moving'; readonly to: GraphTransition}
  /** A newer layout than the one drawn is being laid out. */
  | {readonly type: 'asked'}
  /** The move reached its end. */
  | {readonly type: 'landed'}
  /** Another layout landed. */
  | {readonly type: 'laid'}

/** Neither moving nor awaiting a layout. */
export const relayoutWaitStart: RelayoutWait = {kind: 'resting'}

/** A move to `to` under way. */
const move = (_state: RelayoutWait, event: Extract<RelayoutWaitEvent, {type: 'moving'}>): RelayoutWait => ({kind: 'moving', to: event.to})

/** Whatever was moving or awaited, the layout that landed ends it. */
const laid = (): RelayoutWait => relayoutWaitStart

/** The lifecycle of a move and the relayout of its scope asked for during it (`RelayoutWait`): `useViewChange` runs it. */
export const relayoutWaitMachine = defineMachine<RelayoutWait, RelayoutWaitEvent>()({
  states: {
    resting: {on: {moving: move, asked: ignore, landed: ignore, laid: ignore}},
    moving: {
      on: {
        moving: (state, event) => (event.to === state.to ? state : move(state, event)),
        // A layout asked for mid-move is awaited, past the move's end if need be.
        asked: state => ({kind: 'awaiting', to: state.to}),
        landed: () => relayoutWaitStart,
        laid,
      },
    },
    awaiting: {
      on: {
        moving: (state, event) => (event.to === state.to ? state : move(state, event)),
        asked: ignore,
        // The move landing before the layout asked for doesn't end the wait.
        landed: ignore,
        laid,
      },
    },
  },
})
