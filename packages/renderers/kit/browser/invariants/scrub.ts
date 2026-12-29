import type {EdgeMeasurement} from './edges.js'
import type {FrameMeasurement} from './frame.js'
import {stackingFailures} from './stacking.js'

export {stackingFailures, type StackedCard, type StackedFrame} from './stacking.js'

/** An edge drawn at least this opaque is drawn in full. */
const fullyDrawn = 0.999

/** How near a step, in progress, a frame is the frame held there. */
const heldWithin = 1e-6

/**
 * Relationships a scenario is known to drop mid-move, by scenario name then edge key, each with its reason
 * (`known-fades.json`): a card's own move carries it across the route's course, so no route between the same ports
 * stays clear of it and the transition fades the route instead. The list only shrinks: a listed edge that is drawn in
 * full throughout fails the check, so a fix must take it off.
 */
export type KnownFades = Readonly<Record<string, string>>

/**
 * A relationship drawn in full between the same two cards at progress 0 and 1 is drawn in full in every frame in
 * between, however its route changes as the cards move: it never fades out on one route and in on another. One whose
 * cards or presence change is exempt. Edges are matched by their key (`data-edge-key`, or a database's
 * `data-link-key`) and their two cards. An edge in `known` may drop; one that no longer does is reported, so the list
 * only shrinks.
 */
/** A scrubbed frame's progress and the relationships it draws (`measureEdges`). */
export interface EdgeFrame {
  progress: number
  edges: readonly EdgeMeasurement[]
}

export function droppedEdges(frames: readonly EdgeFrame[], known: KnownFades = {}): string[] {
  const identity = (edge: EdgeMeasurement) => JSON.stringify([edge.id, edge.from, edge.to])
  const full = (frame: EdgeFrame | undefined) => new Set((frame?.edges ?? []).filter(edge => edge.opacity >= fullyDrawn).map(identity))
  const start = full(frames.find(frame => frame.progress === 0)),
    end = full(frames.find(frame => frame.progress === 1))
  const drawnAtStart = new Map((frames.find(frame => frame.progress === 0)?.edges ?? []).map(edge => [identity(edge), edge]))
  const kept = [...start].flatMap(key => {
    const edge = drawnAtStart.get(key)
    return edge && end.has(key) ? [{key, edge}] : []
  })
  const failures: string[] = []
  const dropping = new Set<string>()
  for (const frame of frames) {
    const drawn = new Map(frame.edges.map(edge => [identity(edge), edge.opacity]))
    for (const {key, edge} of kept) {
      const opacity = drawn.get(key) ?? 0
      if (opacity >= fullyDrawn) continue
      dropping.add(edge.id)
      if (!Object.hasOwn(known, edge.id)) {
        failures.push(`${frame.progress}: dropped edge ${edge.id} (${edge.from} → ${edge.to}) at opacity ${opacity.toFixed(3)}`)
      }
    }
  }
  for (const id of Object.keys(known)) {
    if (!dropping.has(id)) failures.push(`known drop ${id} is drawn in full throughout: take it off known-fades.json`)
  }
  return failures
}

/**
 * Checks a dense scrub (forward then backward over the same values): no
 * per-frame issues, the same framing throughout, neutral endpoints, the
 * same frame at a progress whichever way it was reached, and cards that keep
 * apart at rest and pass over others only on top while they move
 * (`stackingFailures`). The frames at progress 0 and 1 are at rest, and so are
 * those at any of `steps`, where a host may hold.
 */
export function scrubFailures(frames: readonly FrameMeasurement[], steps: readonly number[] = []): string[] {
  const failures: string[] = []
  const framing = frames.find(frame => frame.viewBox !== undefined)?.viewBox
  const seen = new Map<number, string>()
  for (const frame of frames) {
    for (const issue of frame.issues) failures.push(`${frame.progress}: ${issue}`)
    if (frame.viewBox !== framing) failures.push(`${frame.progress}: framing changed to ${frame.viewBox} from ${framing}`)
    if ((frame.progress === 0 || frame.progress === 1) && frame.decorated.length) {
      failures.push(`${frame.progress}: change decoration at an endpoint: ${frame.decorated.join(', ')}`)
    }
    const geometry = JSON.stringify(
      frame.cards
        .map(card =>
          JSON.stringify([card.id, card.order, card.opacity.toFixed(3), ...Object.values(card.box).map(value => value.toFixed(1))]),
        )
        .toSorted(),
    )
    const previous = seen.get(frame.progress)
    if (previous !== undefined && previous !== geometry) failures.push(`${frame.progress}: frame differs between directions`)
    seen.set(frame.progress, geometry)
  }
  // A progress draws the same frame from either direction (above), so the scrub's frames in progress order are one
  // pass through the comparison.
  const pass = [...new Map(frames.filter(frame => !frame.nests).map(frame => [frame.progress, frame])).values()].toSorted(
    (a, b) => a.progress - b.progress,
  )
  const held = (progress: number) => progress === 0 || progress === 1 || steps.some(step => Math.abs(step - progress) < heldWithin)
  failures.push(...stackingFailures(pass, frame => held(frame.progress)))
  return failures
}
