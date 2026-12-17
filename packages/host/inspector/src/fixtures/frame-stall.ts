// A renderer frame's stalled resize, while a stage waits for the frame to arrive at its height: Chrome sends a sandboxed,
// out-of-process frame its next size only once the frame's compositor has drawn at the size before, and that compositor
// can stop drawing for good. Raster work scheduled while the raster for the size before still runs may never run, so the
// frame never commits again: its element is laid out at its new size while its document keeps the old one. A hidden
// frame drops the raster its compositor waits for, and once shown again it is sent its size. So a frame stalled for
// `FRAME_STALL_MS` is hidden for a rendering of the page and shown again, as often as the stall lasts that long again.
import {after, createActor, defineMachine, emit, ignore, type Actor} from '@githubnext/projections-machine'
import {FRAME_HIDDEN_MS, FRAME_STALL_MS} from './constants.js'

/**
 * `watching`: the frame's document has the height its element is laid out at, or the host hasn't applied the new one
 * yet (a late resize, which is left alone). `stalled`: the element has a height its document doesn't, since this
 * `episode` began. `hiding`: the frame is hidden until the page has rendered it so. `stopped`: the stage stopped
 * waiting. `episode` counts stalls, so each one's timer is its own.
 */
export type FrameStall =
  | {readonly kind: 'watching'; readonly episode: number}
  | {readonly kind: 'stalled'; readonly episode: number}
  | {readonly kind: 'hiding'; readonly episode: number}
  | {readonly kind: 'stopped'}

export type FrameStallEvent =
  /** A measurement of the frame: whether its element is laid out at a height its document doesn't have. */
  | {readonly type: 'measured'; readonly stalled: boolean}
  /** The stall has lasted `FRAME_STALL_MS`. */
  | {readonly type: 'elapsed'}
  /** The page has rendered the frame hidden, and kept it so for `FRAME_HIDDEN_MS`. */
  | {readonly type: 'hidden'}
  /** The stage stopped waiting for the frame: it arrived, ran out of time or was replaced. */
  | {readonly type: 'stop'}

/** Hide the frame (`visibility`, so it isn't laid out again and nobody hears of a resize), or show it as it was. */
export type FrameStallEffect = {readonly type: 'hide'} | {readonly type: 'show'}

/** Waits for the page to render the hidden frame, then sends `hidden`. */
export interface FrameStallActivity {
  readonly type: 'render'
  readonly key: string
}

const shown = (event: Extract<FrameStallEvent, {type: 'measured'}>, episode: number): FrameStall =>
  event.stalled ? {kind: 'stalled', episode: episode + 1} : {kind: 'watching', episode}

export const frameStallMachine = defineMachine<FrameStall, FrameStallEvent, FrameStallEffect, FrameStallActivity>()({
  states: {
    watching: {
      on: {
        measured: (state, event) => shown(event, state.episode),
        elapsed: ignore,
        hidden: ignore,
        stop: () => ({kind: 'stopped'}),
      },
    },
    stalled: {
      on: {
        measured: (state, event) => (event.stalled ? state : {kind: 'watching', episode: state.episode}),
        elapsed: state => emit<FrameStall, FrameStallEffect>({kind: 'hiding', episode: state.episode}, {type: 'hide'}),
        hidden: ignore,
        stop: () => ({kind: 'stopped'}),
      },
      activities: state => [after(`stall:${state.episode}`, FRAME_STALL_MS, {type: 'elapsed'})],
    },
    hiding: {
      on: {
        // A hidden frame's measurements say nothing of the stall.
        measured: ignore,
        elapsed: ignore,
        hidden: state => emit<FrameStall, FrameStallEffect>({kind: 'watching', episode: state.episode}, {type: 'show'}),
        // A stage that stops waiting never leaves its frame hidden.
        stop: () => emit<FrameStall, FrameStallEffect>({kind: 'stopped'}, {type: 'show'}),
      },
      activities: state => [{type: 'render', key: `render:${state.episode}`}],
    },
    stopped: {on: {measured: ignore, elapsed: ignore, hidden: ignore, stop: ignore}},
  },
})

/**
 * Watches `iframe` for a stalled resize while a stage waits for it to arrive at its height: `measured` with its
 * document's height (`innerHeight`) after each measurement, and `stop` once the wait ends, however it ends.
 */
export function stallWatch(iframe: HTMLIFrameElement): {measured: (inner: number) => void; stop: () => void} {
  let visibility = iframe.style.visibility
  const actor: Actor<FrameStall, FrameStallEvent> = createActor(frameStallMachine, {
    state: {kind: 'watching', episode: 0},
    effects: {
      hide: () => {
        visibility = iframe.style.visibility
        iframe.style.visibility = 'hidden'
      },
      show: () => {
        iframe.style.visibility = visibility
      },
    },
    activities: {
      render: (_activity, {send}) => {
        // Two animation frames: the second starts after the first's rendering, which drew the frame hidden.
        let timer: ReturnType<typeof setTimeout> | undefined
        let frame = requestAnimationFrame(() => {
          frame = requestAnimationFrame(() => {
            timer = setTimeout(() => send({type: 'hidden'}), FRAME_HIDDEN_MS)
          })
        })
        return () => {
          cancelAnimationFrame(frame)
          clearTimeout(timer)
        }
      },
    },
  })
  actor.start()
  return {
    measured: inner => actor.send({type: 'measured', stalled: Math.abs(iframe.clientHeight - inner) > 1}),
    stop: () => {
      actor.send({type: 'stop'})
      actor.stop()
    },
  }
}
