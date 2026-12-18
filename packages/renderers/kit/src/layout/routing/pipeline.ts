// The router's passes in order, as data: what each reads and writes, and where routing may stop early.
import {passPolishSamples} from '../../constants.js'
import {crossingWork} from '../../routes/crossing-work.js'
import {routingWork} from '../routing-work.js'
import type {Spline} from '../../splines.js'
import {build, draw} from './build.js'
import type {RoutingContext, Segment} from './context.js'
import type {DrawnRoute, RoutePlan} from './segment.js'
import {untangleConverging} from './converge.js'
import {rebuildCorridors} from './corridors-again.js'
import {assign, byLeaving} from './ports.js'
import {separateRuns} from './separate.js'
import {swapCrossingTrunks} from './trunk-swaps.js'
import {unhide} from './unhide.js'

/** Every pass of routing, by name. */
export type PassName = 'ports' | 'build' | 'separate' | 'untangle' | 'corridors' | 'trunks' | 'unhide'

/** A segment field a pass can read or write: one of its plan's (`RoutePlan`) or its drawn route's (`DrawnRoute`). */
export type SegmentField = keyof RoutePlan | keyof DrawnRoute

/**
 * A pass: what it does, the segment fields it reads and writes (a test checks it reads and writes no others), and the
 * transition itself. A segment's identity (`key`, `from`, `to`, `lead`, `bundle`) never changes, so isn't listed.
 */
export interface Pass {
  /** What it does, in a sentence. */
  readonly does: string
  readonly reads: readonly SegmentField[]
  readonly writes: readonly SegmentField[]
  /** Whether it raises crowding (`RoutingContext.crowding`), which decides whether routing stops early. */
  readonly crowds: boolean
  /** The crossing work it may spend polishing, each time it runs (`passPolishSamples`). */
  readonly budget: number
  /** Runs the pass on the routing state and returns the state it leaves. */
  readonly run: (ctx: RoutingContext) => RoutingContext
}

/** A pass run for its effect on the state's segments, returning the state. */
const editing =
  (edit: (ctx: RoutingContext) => void) =>
  (ctx: RoutingContext): RoutingContext => {
    edit(ctx)
    return ctx
  }

/** What drawing a route from its plan reads (`draw`): the whole plan, and the courses of the routes it weighs. */
const drawing = ['start', 'end', 'slides', 'late', 'around', 'run', 'route'] as const satisfies readonly SegmentField[]
/** What drawing a route again writes: its drawn route. */
const redrawn = ['route', 'bend', 'band', 'track'] as const satisfies readonly SegmentField[]
/** What a pass that moves runs reads besides: where each route turns. */
const turning = ['band', 'track'] as const satisfies readonly SegmentField[]

/** Every pass. A pass named in `PassName` and missing here, or here and not named, fails to compile. */
export const passes: Readonly<Record<PassName, Pass>> = {
  ports: {
    does: 'Gives each route into a card a port on its in face, in the order the routes leave their sources.',
    reads: ['start', 'end', 'route'],
    writes: ['end'],
    crowds: false,
    budget: passPolishSamples.ports,
    run: editing(ctx => {
      for (const [target, list] of ctx.incoming) assign(ctx, target, byLeaving(ctx, list))
    }),
  },
  build: {
    does: 'Builds every route: one S through a clear gap, else a corridor between cards, else ELK’s course.',
    reads: drawing,
    writes: ['start', ...redrawn],
    crowds: false,
    budget: passPolishSamples.build,
    run: editing(ctx => {
      for (const list of ctx.segments.values()) for (const segment of list) build(ctx, segment)
    }),
  },
  separate: {
    does: 'Turns routes leaving one port together, and puts runs sharing a gap on tracks of their own.',
    reads: [...drawing, ...turning],
    writes: ['run', ...redrawn],
    crowds: true,
    budget: passPolishSamples.separate,
    run: editing(separateRuns),
  },
  untangle: {
    does: 'Untangles routes converging on one card: turns early or late, swaps trunks, takes another way or swaps ports.',
    reads: [...drawing, ...turning],
    writes: ['start', 'end', 'run', 'late', 'around', ...redrawn],
    crowds: false,
    budget: passPolishSamples.untangle,
    run: editing(untangleConverging),
  },
  corridors: {
    does: 'Places corridor routes again against every route built after them.',
    reads: drawing,
    writes: redrawn,
    crowds: false,
    budget: passPolishSamples.corridors,
    run: editing(rebuildCorridors),
  },
  trunks: {
    does: 'Swaps the trunks of two direct routes into one card that still cross.',
    reads: [...drawing, ...turning],
    writes: ['run', ...redrawn],
    crowds: false,
    budget: passPolishSamples.trunks,
    run: editing(swapCrossingTrunks),
  },
  unhide: {
    does: 'Moves a route off one drawn differently that it still runs along, crossing routes if it must.',
    reads: [...drawing, ...turning],
    writes: ['run', ...redrawn],
    crowds: false,
    budget: passPolishSamples.unhide,
    run: editing(unhide),
  },
}

/**
 * Where routing may stop early, its routes never used (see `Redone`): `widest`, once crowding says the next try is at
 * the widest gap; `final`, once crowding is final and says the try is redone.
 */
export type Checkpoint = 'widest' | 'final'

/** One step of the pipeline: a pass, or a checkpoint where routing may stop. */
export type Step = {readonly pass: PassName; readonly why: string} | {readonly checkpoint: Checkpoint; readonly why: string}

/** Routing, in order. Past its own polish budget (`Pass.budget`), a pass leaves the rest of its routes as they are. */
export const pipeline: readonly Step[] = [
  {pass: 'ports', why: 'First where each route leaves its source, then where it enters its target.'},
  {pass: 'build', why: 'Every route, against the ports.'},
  {pass: 'separate', why: 'Trunks turn together, and runs sharing a gap take tracks.'},
  {checkpoint: 'widest', why: 'Crowding only grows: at the widest gap’s, the next try is at that gap whatever happens next.'},
  {pass: 'untangle', why: 'Routes converging on one card never cross.'},
  {pass: 'separate', why: 'Turns moved to keep converging routes apart may now lie on another gap’s runs.'},
  {checkpoint: 'final', why: 'Crowding is final: only `separate` raises it, so a try it redoes needs nothing more.'},
  {pass: 'corridors', why: 'Corridor routes were placed against the routes built before them: placed again against them all.'},
  {pass: 'trunks', why: 'Two direct routes into one card that still cross change places with their trunks.'},
  {pass: 'unhide', why: 'Where two routes drawn differently still run on one course, one moves off it.'},
]

/** What one pass did, for the trace (`routingTrace`). */
export interface PassTrace {
  readonly pass: PassName
  /** Its index in `pipeline`. */
  readonly step: number
  /** The segments (`Segment.key`) whose route it changed. */
  readonly changed: readonly string[]
  /** The crossing work it spent (`crossingWork.walked`). */
  readonly walked: number
  /** Crowding after it ran. */
  readonly crowding: number
  /** Whether it spent its polish budget (`Pass.budget`), leaving the rest of its routes as they were. */
  readonly exhausted: boolean
}

/**
 * A debugging trace of every pass routing runs, off unless turned on (`enabled`): what each changed and spent, so "why
 * does this route look like this?" names the pass that moved it. Not exported from the kit.
 */
export const routingTrace: {enabled: boolean; log: PassTrace[]} = {enabled: false, log: []}

/** What a test watches each pass do (see `routingChecks`). */
export interface PassObserver {
  readonly before?: (pass: PassName, ctx: RoutingContext, step: number) => void
  readonly after?: (pass: PassName, ctx: RoutingContext, step: number) => void
}

/**
 * Checks of every pipeline run, off unless a test turns them on. `drawn`: a pass must leave every segment drawn as its
 * plan draws now (`draw`), so no stale drawing survives it; checked until a pass in the run spends its budget, after
 * which a route drawn while polishing differs, rightly, from one drawn without. `observers` watch every pass, before
 * and after it runs.
 */
export const routingChecks: {drawn: boolean; observers: PassObserver[]} = {drawn: false, observers: []}

/** What a pipeline run is given: when to stop at a checkpoint, and what to do after each pass. */
export interface PipelineOptions {
  /** Whether routing stops at a checkpoint, its routes never used. */
  readonly stop?: (checkpoint: Checkpoint, ctx: RoutingContext) => boolean
  /** Called after every pass with the state it left (tests check invariants here, naming the pass that broke one). */
  readonly after?: (pass: PassName, ctx: RoutingContext, step: number) => void
}

/** Runs the pipeline on a routing state: the state it leaves, and the checkpoint it stopped at, if it stopped. */
export function runPipeline(ctx: RoutingContext, {stop, after}: PipelineOptions = {}): {ctx: RoutingContext; stopped?: Checkpoint} {
  let state = ctx
  let spent = false
  for (const [step, entry] of pipeline.entries()) {
    if ('checkpoint' in entry) {
      if (stop?.(entry.checkpoint, state)) return {ctx: state, stopped: entry.checkpoint}
      continue
    }
    const tracing = routingTrace.enabled
    const routes = tracing ? routesOf(state) : undefined
    const pass = passes[entry.pass]
    for (const observer of routingChecks.observers) observer.before?.(entry.pass, state, step)
    const from = crossingWork.walked
    state.budget = {from, samples: pass.budget}
    state = pass.run(state)
    const walked = crossingWork.walked - from
    const exhausted = walked >= pass.budget
    if (exhausted) routingWork.exhausted[entry.pass]++
    spent ||= exhausted
    if (routes) {
      const changed = state.all().flatMap(segment => (sameRoute(routes.get(segment), segment.route) ? [] : [segment.key]))
      routingTrace.log.push({pass: entry.pass, step, changed, walked, crowding: state.crowding, exhausted})
    }
    // Observers see the pass as it left the state, before the check below draws anything again.
    for (const observer of routingChecks.observers) observer.after?.(entry.pass, state, step)
    if (routingChecks.drawn && !spent) checkDrawn(entry.pass, state)
    after?.(entry.pass, state, step)
  }
  return {ctx: state}
}

/** Throws when a pass left a segment drawn other than its plan draws now (see `routingChecks`). */
export function checkDrawn(pass: PassName, ctx: RoutingContext): void {
  for (const segment of ctx.all()) {
    const kept = segment.drawn
    if (!kept) continue
    const {drawn} = draw(ctx, segment)
    const same =
      sameRoute(kept.route, drawn.route) &&
      samePair(kept.bend, drawn.bend) &&
      samePair(kept.band, drawn.band) &&
      kept.track === drawn.track &&
      kept.start?.x === drawn.start?.x &&
      kept.start?.y === drawn.start?.y
    if (!same) throw new Error(`The ${pass} pass left "${segment.key}" drawn other than its plan draws.`)
  }
}

/** Whether two optional pairs (a bend, a band) are the same numbers. */
function samePair(a: readonly [number, number] | undefined, b: readonly [number, number] | undefined): boolean {
  return a === b || (!!a && !!b && a[0] === b[0] && a[1] === b[1])
}

/** Each segment's route now. */
function routesOf(ctx: RoutingContext): Map<Segment, Spline | undefined> {
  return new Map(ctx.all().map(segment => [segment, segment.route]))
}

/**
 * Whether two routes run the same course, point for point: a move a pass tries and undoes builds the route again, a new
 * spline on the old course, which it didn't change.
 */
function sameRoute(a: Spline | undefined, b: Spline | undefined): boolean {
  if (a === b) return true
  return !!a && !!b && a.length === b.length && a.every((point, index) => point.x === b.at(index)?.x && point.y === b.at(index)?.y)
}
