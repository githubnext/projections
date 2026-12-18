// The lifecycle of a probe call waiting on a selection from the host (`hostSelected`): the host's `select` reaching the
// renderer's document, the renderer drawing it, then the frames in which the SDK reveals it and the browser paints.
import {defineMachine, emit, ignore} from '@githubnext/projections-machine'
import {settleFrames} from '../constants.js'

/** What the document has heard so far: the host's latest selection, and the selection the renderer says it shows. */
interface Heard {
  /** The item the host last selected (`null` for none, and before any `select`). */
  readonly host: string | null
  /** The item the renderer says it shows selected (`selectionAttribute`), or `undefined` while it has never said. */
  readonly drawn: string | null | undefined
}

/** One call's wait: its number, and the selection (`null` for none) it waits for. */
interface Wait {
  readonly wait: number
  readonly id: string | null
}

/**
 * Where the document's wait is. `idle`: no call waits; `arriving`: the host's selection hasn't reached the document yet;
 * `drawing`: it has, and the renderer, which says what it shows selected, hasn't drawn it yet; `settling`: counting the
 * `frames` run since, the first of which is where the SDK reveals it.
 */
export type HostSelection =
  | ({readonly kind: 'idle'} & Heard)
  | ({readonly kind: 'arriving'} & Heard & Wait)
  | ({readonly kind: 'drawing'} & Heard & Wait)
  | ({readonly kind: 'settling'; readonly frames: number} & Heard & Wait)

/** What moves it on. */
export type HostSelectionEvent =
  /** A probe call waits for the host's selection of `id`, superseding any call still waiting. */
  | {readonly type: 'wait'; readonly wait: number; readonly id: string | null}
  /** The host's `select` reached the document. */
  | {readonly type: 'select'; readonly id: string | null}
  /** The renderer said which item it shows selected. */
  | {readonly type: 'drawn'; readonly id: string | null}
  /** An animation frame ran while settling. */
  | {readonly type: 'frame'}

/** Answers the call numbered `wait` (`resolve`), or gives it up for a later one (`abandon`). */
export type HostSelectionEffect = {readonly type: 'resolve'; readonly wait: number} | {readonly type: 'abandon'; readonly wait: number}

/** What it keeps running: a watch on the host's messages and the renderer's selection, and frames while settling. */
export type HostSelectionActivity = {readonly type: 'watch'; readonly key: 'watch'} | {readonly type: 'frames'; readonly key: string}

/** Nothing heard and nothing waited for, as the probe loads. */
export const hostSelectionStart: HostSelection = {kind: 'idle', host: null, drawn: undefined}

const watch: HostSelectionActivity = {type: 'watch', key: 'watch'}

/** What the call waiting on `wait` does next, given what has been heard: wait for the host, for the renderer, or settle. */
function next(heard: Heard, wait: Wait): HostSelection {
  const {host, drawn} = heard
  if (host !== wait.id) return {kind: 'arriving', host, drawn, ...wait}
  // A renderer that never says what it shows selected is only waited for by the frames.
  if (drawn !== undefined && drawn !== wait.id) return {kind: 'drawing', host, drawn, ...wait}
  return {kind: 'settling', host, drawn, ...wait, frames: 0}
}

const heardOf = (state: HostSelection): Heard => ({host: state.host, drawn: state.drawn})
const waitOf = (state: Wait): Wait => ({wait: state.wait, id: state.id})

/** A wait that starts while none is pending. */
const start = (state: HostSelection, event: Wait) => next(heardOf(state), waitOf(event))
/** A wait that starts while another is pending: the earlier call is given up. */
const supersede = (state: HostSelection & Wait, event: Wait) =>
  emit<HostSelection, HostSelectionEffect>(next(heardOf(state), waitOf(event)), {type: 'abandon', wait: state.wait})
/** What is heard while a call waits moves it on, or back, by what has now been heard. */
const hearHost = (state: HostSelection & Wait, event: {id: string | null}) => next({...heardOf(state), host: event.id}, waitOf(state))
const hearDrawn = (state: HostSelection & Wait, event: {id: string | null}) => next({...heardOf(state), drawn: event.id}, waitOf(state))

export const hostSelectionMachine = defineMachine<HostSelection, HostSelectionEvent, HostSelectionEffect, HostSelectionActivity>()({
  states: {
    idle: {
      on: {
        wait: start,
        select: (state, event): HostSelection => ({...state, host: event.id}),
        drawn: (state, event): HostSelection => ({...state, drawn: event.id}),
        frame: ignore,
      },
      activities: () => [watch],
    },
    arriving: {
      on: {wait: supersede, select: hearHost, drawn: hearDrawn, frame: ignore},
      activities: () => [watch],
    },
    drawing: {
      on: {wait: supersede, select: hearHost, drawn: hearDrawn, frame: ignore},
      activities: () => [watch],
    },
    settling: {
      on: {
        wait: supersede,
        // Settling counts frames from the selection's arrival: hearing it again (or the renderer drawing it) changes nothing.
        select: (state, event) => (event.id === state.id ? state : hearHost(state, event)),
        drawn: (state, event) => (event.id === state.id ? {...state, drawn: event.id} : hearDrawn(state, event)),
        frame: state =>
          state.frames + 1 < settleFrames
            ? {...state, frames: state.frames + 1}
            : emit<HostSelection, HostSelectionEffect>({kind: 'idle', ...heardOf(state)}, {type: 'resolve', wait: state.wait}),
      },
      activities: state => [watch, {type: 'frames', key: `frames:${state.wait}`}],
    },
  },
})
