// A segment of a route: what the passes plan for it, and the route drawn from that plan.
import type {Point} from '../../edge-arrows.js'
import type {Spline} from '../../splines.js'

/**
 * What the passes decide about a segment's route: its ports and how it should be drawn. Never edited in place: a pass
 * that changes it gives the segment a new one (`replan`), so a move is undone by putting the old plan back.
 */
export interface RoutePlan {
  readonly start: Point
  readonly end?: Point | undefined
  /** Where its crossing run should be, as a distance from `start`, when it shares a gap (or must turn early or late). */
  readonly run?: number | undefined
  /** Turns in a later gap rather than with its card's trunk, to keep clear of a converging route. */
  readonly late?: boolean | undefined
  /** Follows ELK's course around the cards rather than one S, to keep clear of a converging route. */
  readonly around?: boolean | undefined
  /** Leaves its card's out face across from its port (see `slide`), being the card's only route out. */
  readonly slides?: boolean | undefined
  /**
   * Goes round the cards and the boundaries round them on their grid (`RoutingGeometry.gridRoute`), this far across from
   * the middles of the gaps between them (0: down the middle), to keep off a route it would cross or run along.
   */
  readonly grid?: number | undefined
}

/** A segment's route as drawn from its plan (`draw`): derived, set only by `build`. */
export interface DrawnRoute {
  readonly route: Spline
  readonly bend?: readonly [number, number]
  /** Where its turns are confined (distances from `start`), for a direct S. */
  readonly band?: readonly [number, number]
  /** Its crossing run's offset from the chosen band's middle (see `RouteOptions.track`). */
  readonly track?: number
  /** Where it leaves, when not its plan's start: across from the port it enters (`RoutePlan.slides`). */
  readonly start?: Point
}

/**
 * One ELK edge's stretch of a relationship's route: who it joins, its plan (`RoutePlan`) and the route drawn from it
 * (`DrawnRoute`). Its other fields read through to those two.
 */
/** Sets a segment's plan (see `replan`), and its drawn route (see `keepDrawing`): only this module holds them. */
let setPlan: (segment: Segment, plan: RoutePlan) => void
let setDrawn: (segment: Segment, drawn: DrawnRoute) => void

export class Segment {
  /** The ELK edge's ID. */
  readonly key: string
  readonly from: string
  readonly to: string
  /** Whether it is its relationship's last stretch, the one with the arrowhead. */
  readonly lead: boolean
  /** How its relationship's route is drawn (`LayoutEdge.bundle`): only routes of one bundle share a port. */
  readonly bundle: string | undefined
  /** The group of relationships drawn as one arrow it belongs to (`LayoutEdge.merge`): they share one port into a card. */
  readonly merge: string | undefined
  #plan: RoutePlan
  #drawn: DrawnRoute | undefined = undefined

  static {
    setPlan = (segment, plan) => {
      segment.#plan = plan
    }
    setDrawn = (segment, drawn) => {
      segment.#drawn = drawn
    }
  }

  constructor(key: string, from: string, to: string, lead: boolean, bundle: string | undefined, plan: RoutePlan, merge?: string) {
    this.key = key
    this.from = from
    this.to = to
    this.lead = lead
    this.bundle = bundle
    this.merge = merge
    this.#plan = plan
  }

  /** What the passes decided for it: changed only through `replan`. */
  get plan(): RoutePlan {
    return this.#plan
  }
  /** The route drawn from its plan: kept only by `build` (`keepDrawing`), none before it is first built. */
  get drawn(): DrawnRoute | undefined {
    return this.#drawn
  }

  /** Where its plan says it leaves (a card's only route out may be drawn leaving elsewhere; see `RoutePlan.slides`). */
  get plannedStart(): Point {
    return this.plan.start
  }
  /** Where it leaves: where its drawn route leaves, or its plan's start. */
  get start(): Point {
    return this.drawn?.start ?? this.plan.start
  }
  get end(): Point | undefined {
    return this.plan.end
  }
  get run(): number | undefined {
    return this.plan.run
  }
  get late(): boolean | undefined {
    return this.plan.late
  }
  get around(): boolean | undefined {
    return this.plan.around
  }
  get slides(): boolean | undefined {
    return this.plan.slides
  }
  get grid(): number | undefined {
    return this.plan.grid
  }
  get route(): Spline | undefined {
    return this.drawn?.route
  }
  get bend(): readonly [number, number] | undefined {
    return this.drawn?.bend
  }
  get band(): readonly [number, number] | undefined {
    return this.drawn?.band
  }
  get track(): number | undefined {
    return this.drawn?.track
  }
}

/** Gives a segment a new plan: its plan with `change`. */
export function replan(segment: Segment, change: Partial<RoutePlan>): void {
  setPlan(segment, {...segment.plan, ...change})
}

/** Puts back a plan a segment had before (a move undone; see `trial`). */
export function resetPlan(segment: Segment, plan: RoutePlan): void {
  setPlan(segment, plan)
}

/**
 * Keeps a segment's drawn route. Only `build.ts`, which draws routes from their plans, may call it (lint holds every
 * other module to that), so a drawn route is always one `draw` made.
 */
export function keepDrawing(segment: Segment, drawn: DrawnRoute): void {
  setDrawn(segment, drawn)
}
