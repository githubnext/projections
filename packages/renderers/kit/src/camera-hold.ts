// The view held in place after a scope switch lands (`useKeptView`): from the landing until the cards' own move has run,
// or `cameraHoldMs` if that move never starts, the drawing is scrolled back wherever a later commit (a new fit, new
// padding) moves it in the stage, so the kept card stays where it was on screen.
import {after, defineMachine, emit, ignore, type Step} from '@githubnext/projections-machine'
import {cameraHoldMs, cameraLeastMovePx} from './constants/scope-camera.js'

/** Where the drawing is laid out in the stage's content, CSS px: unmoved by scrolling (`placedIn`). */
interface Placed {
  readonly x: number
  readonly y: number
}

/**
 * Where the held view is. `free`: nothing holds it. `waiting`: a switch landed at `landing` (its time, which keys its
 * timer) with the drawing placed at `x`, `y`, and the cards' own move hasn't started. `moving`: the cards' move is under
 * way, the drawing still held where it was placed.
 */
export type CameraHold =
  | {readonly kind: 'free'}
  | ({readonly kind: 'waiting'; readonly landing: number} & Placed)
  | ({readonly kind: 'moving'} & Placed)

/** What moves the held view on. */
export type CameraHoldEvent =
  /** A switch landed, its new layout drawn at rest with the drawing placed at `x`, `y`. */
  | ({readonly type: 'landed'; readonly landing: number} & Placed)
  /** A commit drew the drawing placed at `at`, the cards' own move under way or not (`morphing`). */
  | {readonly type: 'drawn'; readonly at: Placed; readonly morphing: boolean}
  /** The cards' move didn't start within `cameraHoldMs` of the landing. */
  | {readonly type: 'timeout'}

/**
 * What the held view asks of the stage: scroll by `x`, `y` to put the drawing back where it was placed and note the
 * view (`scroll`); or let it go, noting the view as it is without the drawing's offset (`release`).
 */
export type CameraHoldEffect = {readonly type: 'scroll'; readonly x: number; readonly y: number} | {readonly type: 'release'}

/** Nothing holds the view. */
export const freeCamera: CameraHold = {kind: 'free'}

const land = (_state: CameraHold, {landing, x, y}: Extract<CameraHoldEvent, {type: 'landed'}>): CameraHold => ({
  kind: 'waiting',
  landing,
  x,
  y,
})

const release = (): Step<CameraHold, CameraHoldEffect> => emit(freeCamera, {type: 'release'})

/**
 * Drawn somewhere else in the stage's content (a new fit or padding moved it, never a scroll: the person may pan), it
 * is scrolled back by as much, and held at its new place; less than `cameraLeastMovePx` is rounding, left as it is.
 */
function holdAt(state: Exclude<CameraHold, {kind: 'free'}>, at: Placed): CameraHold | Step<CameraHold, CameraHoldEffect> {
  if (Math.max(Math.abs(at.x - state.x), Math.abs(at.y - state.y)) < cameraLeastMovePx) return state
  return emit({...state, x: at.x, y: at.y}, {type: 'scroll', x: at.x - state.x, y: at.y - state.y})
}

/** The lifecycle of the view held in place after a scope switch lands (`CameraHold`): `useKeptView` runs it. */
export const cameraHoldMachine = defineMachine<CameraHold, CameraHoldEvent, CameraHoldEffect>()({
  states: {
    free: {on: {landed: land, drawn: ignore, timeout: ignore}},
    waiting: {
      on: {
        landed: land,
        drawn: (state, {at, morphing}) => (morphing ? holdAt({kind: 'moving', x: state.x, y: state.y}, at) : holdAt(state, at)),
        timeout: release,
      },
      activities: state => [after(`hold:${state.landing}`, cameraHoldMs, {type: 'timeout'})],
    },
    moving: {
      on: {
        landed: land,
        // Let go once the cards' move has run, however long a busy machine takes to draw it.
        drawn: (state, {at, morphing}) => (morphing ? holdAt(state, at) : release()),
        timeout: ignore,
      },
    },
  },
})
