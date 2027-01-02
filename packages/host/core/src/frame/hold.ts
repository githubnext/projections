// Whether a renderer frame is held: kept mounted but not shown (the before pane while one frame shows), so it is sent
// nothing to draw until it is shown again, when it catches up with only what changed meanwhile.
import {createActor, defineMachine, emit, ignore, type Actor} from '@githubnext/projections-machine'
import type {
  AnnotationMark,
  FilterPayload,
  HostMessage,
  InitPayload,
  ProgressPayload,
  RendererCapabilities,
  RendererOptions,
} from '@githubnext/projections-renderer-sdk/protocol'
import {environmentOf} from './environment.js'
import {initMessage, marksFor, selectMessage} from './replay.js'

/**
 * What a held frame fell behind on, in the order it catches up: new documents first (they carry the environment),
 * then the host's other settings, then the progress. A part is listed once, however often it changed.
 */
export const holdParts = ['init', 'environment', 'options', 'filter', 'selection', 'hover', 'annotations', 'progress'] as const
export type HoldPart = (typeof holdParts)[number]

export type HoldState =
  /** Shown: the frame is sent each change as it happens. */
  | {kind: 'shown'}
  /** Held: nothing is sent; `behind` is what changed meanwhile, in catch-up order. */
  | {kind: 'held'; behind: readonly HoldPart[]}

export type HoldEvent = {type: 'hold'} | {type: 'release'} | {type: 'changed'; part: HoldPart}

/** Sends a frame that is shown again what it fell behind on while held. */
export interface HoldEffect {
  type: 'catchUp'
  parts: readonly HoldPart[]
}

export const shownFrame: HoldState = {kind: 'shown'}

/** `behind` with `part` too, in catch-up order. */
function withPart(behind: readonly HoldPart[], part: HoldPart): readonly HoldPart[] {
  return behind.includes(part) ? behind : holdParts.filter(each => each === part || behind.includes(each))
}

/** A renderer frame held while hidden (see `HoldState`). */
export const frameHold = defineMachine<HoldState, HoldEvent, HoldEffect>()({
  states: {
    shown: {
      on: {
        hold: () => ({kind: 'held', behind: []}),
        release: ignore,
        // A shown frame was sent the change as it happened.
        changed: ignore,
      },
    },
    held: {
      on: {
        hold: ignore,
        changed: (state, {part}) => ({kind: 'held', behind: withPart(state.behind, part)}),
        release: state =>
          state.behind.length ? emit<HoldState, HoldEffect>(shownFrame, {type: 'catchUp', parts: state.behind}) : shownFrame,
      },
    },
  },
})

/**
 * What a held frame does with each message it would send: records the part it changes, or drops it (`dropped`: a
 * moment's request, a zoom or a mirrored scroll, with nothing shown to apply it to). A message not listed is sent as
 * usual: the frame's viewport, and its answers to the renderer's own requests.
 */
const heldAs: Partial<Record<HostMessage['type'], HoldPart | 'dropped'>> = {
  init: 'init',
  environment: 'environment',
  options: 'options',
  filter: 'filter',
  select: 'selection',
  hover: 'hover',
  annotations: 'annotations',
  progress: 'progress',
  action: 'dropped',
  scroll: 'dropped',
}

/** The frame a hold belongs to: what it holds now, and how it sends its renderer a message and a progress. */
export interface HeldFrame {
  state: () => HeldState
  send: (message: HostMessage) => void
  /** Sends a progress through the frame's flow control, which then waits for its acknowledgement. */
  sendProgress: (progress: ProgressPayload) => void
}

/** A frame's hold (`frameHold`), running: it holds back the messages a held frame would be sent. */
export class FrameHold {
  private readonly actor: Actor<HoldState, HoldEvent>

  constructor(frame: HeldFrame) {
    this.actor = createActor(frameHold, {state: shownFrame, effects: {catchUp: ({parts}) => catchUp(frame, parts)}})
    this.actor.start()
  }

  get held(): boolean {
    return this.actor.getState().kind === 'held'
  }

  set(held: boolean): void {
    this.actor.send({type: held ? 'hold' : 'release'})
  }

  /** Delivers `message` (`deliver`), unless held: then it is recorded as behind, or dropped. */
  pass(message: HostMessage, deliver: () => void): void {
    const as = this.held ? heldAs[message.type] : undefined
    if (as === undefined) deliver()
    else if (as !== 'dropped') this.actor.send({type: 'changed', part: as})
  }

  stop(): void {
    this.actor.stop()
  }
}

/** What a frame holds that its catch-up sends. */
export interface HeldState {
  init: InitPayload
  generation: number
  capabilities: RendererCapabilities | undefined
  options: RendererOptions
  filtering: FilterPayload | undefined
  selection: string | null
  selectionPath: string | undefined
  hovered: string | null
  marks: AnnotationMark[]
  progress: ProgressPayload | undefined
}

type SentPart = Exclude<HoldPart, 'progress'>

/** Each part's message, as the frame holds it now; the progress is its flow's to send. */
const partMessage: Record<SentPart, (state: HeldState) => HostMessage | undefined> = {
  init: state => initMessage(state.init, state.capabilities, state.generation),
  environment: state => ({type: 'environment', ...environmentOf(state.init)}),
  options: state => ({type: 'options', options: state.options}),
  filter: state => state.filtering && {type: 'filter', ...state.filtering},
  selection: state => selectMessage(state.selection, state.selectionPath),
  hover: state => ({type: 'hover', id: state.hovered}),
  annotations: state => state.capabilities && {type: 'annotations', items: marksFor(state.marks, state.capabilities)},
}

/** Whether a catch-up sends `part` itself: the progress is the flow's, and new documents carry the environment. */
const sentItself =
  (parts: readonly HoldPart[]) =>
  (part: HoldPart): part is SentPart =>
    part !== 'progress' && !(part === 'environment' && parts.includes('init'))

/** The messages that bring a frame shown again up to date with `parts`, from what it holds now: each once, at its latest. */
export function caughtUp(parts: readonly HoldPart[], state: HeldState): HostMessage[] {
  return parts
    .filter(sentItself(parts))
    .map(part => partMessage[part](state))
    .filter(message => message !== undefined)
}

/** Sends `frame`, shown again, what changed while it was held (`caughtUp`), then the progress, at their latest. */
function catchUp(frame: HeldFrame, parts: readonly HoldPart[]): void {
  const state = frame.state()
  for (const message of caughtUp(parts, state)) frame.send(message)
  if (parts.includes('progress') && state.progress) frame.sendProgress(state.progress)
}
