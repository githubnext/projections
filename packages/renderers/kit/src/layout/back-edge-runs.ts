// Back edges' runs past the cards: where a run across the layers lies clear of them, and the jogs a way to it takes.
import {arrowHeadReach} from '../arrowhead.js'
import type {Point} from '../edge-arrows.js'
import {routeRadius, routeTail} from '../routes/s-bend.js'
import {sampleSpline} from '../splines.js'
import type {CycleRouting, Frame, Span} from './cycle-frame.js'

/** How far a back edge's run lies past the face it leaves: a forward route's tail stub and full turn. */
export const leaveDepth = routeTail + routeRadius
/** How far a back edge's run lies past the face it enters: a full turn and its arrowhead's lead-in, as between layers. */
export const enterDepth = routeRadius + arrowHeadReach + 2
/** Space between a back edge's runs or lanes and another route beside it. */
export const laneSpacing = 8
/** Space a back edge's run keeps from a card it passes. */
const runClearance = 10
/** A boundary's heading band (see `boundaryPadding`), which back edges keep clear of. */
const headingBand = 52

/** What back edges keep clear of: cards and boundaries' headings, and every route's course. */
export interface Obstacles {
  /** Cards, blocks and boundaries' heading bands, by ID. */
  cards: [string, Span][]
  /** Cards, blocks and whole boundaries, which lanes go beside. */
  walls: Span[]
  /** Every route's course, sampled, by route ID. */
  courses: Map<string, Point[]>
}

export function obstacles(input: CycleRouting, frame: Frame): Obstacles {
  const cards: [string, Span][] = []
  const walls: Span[] = []
  for (const [id, box] of input.boxes) {
    const extent = frame.span(box)
    walls.push(extent)
    if (!input.groups.has(id)) cards.push([id, extent])
    // A boundary's heading is its top band, whichever way its layers run.
    else if (input.direction === 'DOWN') cards.push([id, {...extent, a1: Math.min(extent.a1, extent.a0 + headingBand)}])
    else cards.push([id, {...extent, c1: Math.min(extent.c1, extent.c0 + headingBand)}])
  }
  const courses = new Map<string, Point[]>()
  for (const [id, route] of input.routes) courses.set(id, sampleSpline(route, 3))
  return {cards, walls, courses}
}

/** The cards (but `own`) a run at `along`, across from `c0` to `c1`, would pass too close to. */
export function blocking(found: Obstacles, along: number, c0: number, c1: number, own: ReadonlySet<string>): Span[] {
  const [low, high] = c0 < c1 ? [c0, c1] : [c1, c0]
  return found.cards
    .filter(
      ([id, card]) =>
        !own.has(id) &&
        along > card.a0 - runClearance &&
        along < card.a1 + runClearance &&
        high > card.c0 - runClearance &&
        low < card.c1 + runClearance,
    )
    .map(([, card]) => card)
}

/** Whether a run at `along`, across from `c0` to `c1`, runs along another route's course for more than a crossing. */
function onCourse(found: Obstacles, frame: Frame, along: number, c0: number, c1: number): boolean {
  const [low, high] = c0 < c1 ? [c0, c1] : [c1, c0]
  for (const course of found.courses.values()) {
    let beside = 0
    for (const point of course) {
      if (Math.abs(frame.along(point) - along) < laneSpacing / 2 && frame.across(point) > low && frame.across(point) < high) beside++
    }
    if (beside > 3) return true
  }
  return false
}

/**
 * The first run at or past `from` (further along, at most `limit`) clear of cards and off other routes' courses. A run a
 * card blocks moves past that card, `depth` beyond it as past the face it leaves, so a taller card toward the lanes is
 * passed beneath, never through; one on another route's course moves on a step at a time, but never past a card into
 * another gap or past `limit` for it: there it keeps the first place clear of cards, on that course.
 */
export function runPast(
  found: Obstacles,
  frame: Frame,
  from: number,
  depth: number,
  c0: number,
  c1: number,
  own: ReadonlySet<string>,
  limit = Infinity,
): number {
  let along = from
  let clear: number | undefined
  for (let tries = 0; tries < 64 && along <= limit; tries++) {
    const blockers = blocking(found, along, c0, c1, own)
    if (blockers.length) {
      if (clear !== undefined) return clear
      along = Math.max(...blockers.map(card => card.a1)) + depth
    } else if (onCourse(found, frame, along, c0, c1)) {
      clear ??= along
      along += 2
    } else return along
  }
  return clear ?? Math.min(along, limit)
}

/** Where a back edge's way down to its run jogs aside: along the layers, and the column it takes. */
export interface Jog {
  along: number
  across: number
}

/** The cards (but `own`) a way along the layers at `column`, from `from` to `to`, would pass too close to. */
export function onWay(found: Obstacles, column: number, from: number, to: number, own: ReadonlySet<string>): Span[] {
  return found.cards
    .filter(
      ([id, card]) =>
        !own.has(id) &&
        column > card.c0 - runClearance &&
        column < card.c1 + runClearance &&
        to > card.a0 - runClearance &&
        from < card.a1 + runClearance,
    )
    .map(([, card]) => card)
}

/** Columns past `from` toward the lanes just clear of a card, nearest first: where a way along the layers may jog to. */
function jogColumns(found: Obstacles, from: number): number[] {
  return [...new Set(found.cards.map(([, card]) => card.c1 + runClearance))]
    .filter(column => column > from + 2 * routeRadius)
    .toSorted((a, b) => a - b)
}

/**
 * A jog off a back edge's way from its card's face (at `face.a`) to its run at `run`, when a card lies on it: a run
 * past a taller card toward the lanes (see `runPast`) can lie past cards after the source too, in a boundary laid out on
 * its own. The way jogs, at `along` in the gap right after the face, toward the lanes to the first column clear of cards
 * all the way to the run. Nothing when the way is clear, or when no column is.
 */
export function jogPast(
  found: Obstacles,
  face: {a: number; c: number},
  along: number,
  run: number,
  own: ReadonlySet<string>,
): Jog | undefined {
  const ahead = onWay(found, face.c, face.a, run, own)
  if (!ahead.length || along > Math.min(...ahead.map(card => card.a0)) - runClearance) return undefined
  const column = jogColumns(found, face.c).find(
    value => !onWay(found, value, along, run, own).length && !blocking(found, along, face.c, value, own).length,
  )
  return column === undefined ? undefined : {along, across: column}
}

/**
 * A back edge's run past its target (see `runPast`), and the jog its way back up to the target takes when cards lie on
 * it (see `jogPast`): from a column clear of them, whose run need only clear the cards from there to the lanes.
 */
export function returnRun(
  found: Obstacles,
  frame: Frame,
  end: {a: number; c: number},
  far: number,
  own: ReadonlySet<string>,
  limit: number,
): {along: number; jog?: Jog | undefined} {
  const along = end.a + enterDepth
  const straight = runPast(found, frame, along, enterDepth, end.c, far, own, limit)
  const ahead = onWay(found, end.c, end.a, straight, own)
  if (!ahead.length || along > Math.min(...ahead.map(card => card.a0)) - runClearance) return {along: straight}
  for (const column of jogColumns(found, end.c)) {
    if (blocking(found, along, end.c, column, own).length) continue
    const run = runPast(found, frame, along, enterDepth, column, far, own, limit)
    if (!onWay(found, column, along, run, own).length) return {along: run, jog: {along, across: column}}
  }
  return {along: straight}
}
