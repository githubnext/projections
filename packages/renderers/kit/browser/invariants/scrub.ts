import type {CardBox, EdgeMeasurement} from './edges.js'
import type {FrameMeasurement} from './frame.js'
import {levelWith} from './course-level.ts'

/** An edge drawn at least this opaque is drawn in full. */
const fullyDrawn = 0.999

/** A scrubbed frame this near a step (or either end) is drawn as that step's layout holds it. */
export const heldWithin = 0.005

/**
 * Relationships a scenario is known to drop mid-move, by scenario name then edge key, each with its reason
 * (`known-fades.json`): a card's own move carries it across the route's course, so no route between the same ports
 * stays clear of it and the transition fades the route instead. The list only shrinks: a listed edge that is drawn in
 * full throughout fails the check, so a fix must take it off.
 */
export type KnownFades = Readonly<Record<string, string>>

/**
 * A scrubbed frame's progress and the relationships it draws (`measureEdges`); at progress 0 and 1 and where the
 * renderer holds still between, their courses and the cards drawn (`measureCardBoxes`), for the exception
 * `passesRoundCard` names.
 */
export interface EdgeFrame {
  progress: number
  edges: readonly EdgeMeasurement[]
  cardBoxes?: readonly CardBox[]
}

interface Point {
  x: number
  y: number
}

const oppositeSides = new Map([
  ['left', 'right'],
  ['right', 'left'],
  ['above', 'below'],
  ['below', 'above'],
])

/**
 * Which side of `card` a course passes: run from beyond one end of the card to beyond the other, every point level with
 * the card lying to one side of it. The points level with it include where each step of the course crosses either end
 * of the card's span, so a sparse course that cuts through the card between its points never reads as passing beside
 * it. Undefined when it doesn't pass the card that way.
 */
function sideOf(course: readonly Point[], card: CardBox): string | undefined {
  const along = (axis: 'x' | 'y', low: number, high: number, across: 'x' | 'y', before: number, after: number, names: [string, string]) => {
    if (!course.some(point => point[axis] < low) || !course.some(point => point[axis] > high)) return undefined
    // Never empty: running from beyond one end to beyond the other, the course crosses both.
    const level = levelWith(course, axis, low, high)
    if (level.every(point => point[across] < before)) return names[0]
    if (level.every(point => point[across] > after)) return names[1]
    return undefined
  }
  return (
    along('y', card.top, card.bottom, 'x', card.left, card.right, ['left', 'right']) ??
    along('x', card.left, card.right, 'y', card.top, card.bottom, ['above', 'below'])
  )
}

/**
 * The deliberate exception to a relationship staying drawn while it moves (the round-card exception in the kit graphs guide): where the two layouts a move
 * runs between route it past a card both draw, but on opposite sides, any route between would cross the card, so it
 * fades out on one course and in on the other instead. True when, of the frames holding courses and cards (at progress
 * 0 and 1, and where the renderer holds still between), the nearest either side of `progress` that draw it in full
 * both run it past such a card, end to end, on opposite sides of it.
 */
export function passesRoundCard(id: string, frames: readonly EdgeFrame[], progress: number): boolean {
  const course = (frame: EdgeFrame) =>
    frame.edges.find(edge => edge.id === id && edge.opacity >= fullyDrawn && (edge.course?.length ?? 0) > 0)
  const held = frames.filter(frame => frame.cardBoxes !== undefined && course(frame) !== undefined)
  const start = held.filter(frame => frame.progress < progress).toSorted((a, b) => b.progress - a.progress)[0]
  const end = held.filter(frame => frame.progress > progress).toSorted((a, b) => a.progress - b.progress)[0]
  const [before, after] = [start && course(start), end && course(end)]
  if (!before?.course || !after?.course) return false
  const later = new Map((end?.cardBoxes ?? []).map(card => [card.id, card]))
  return (start?.cardBoxes ?? []).some(card => {
    const moved = later.get(card.id)
    if (!moved || card.id === before.from || card.id === before.to) return false
    const [was, now] = [sideOf(before.course ?? [], card), sideOf(after.course ?? [], moved)]
    return was !== undefined && now !== undefined && oppositeSides.get(was) === now
  })
}

/**
 * A relationship drawn in full between the same two cards at progress 0 and 1 is drawn in full in every frame in
 * between, however its route changes as the cards move: it never fades out on one route and in on another. One whose
 * cards or presence change is exempt. Edges are matched by their key (`data-edge-key`, or a database's
 * `data-link-key`) and their two cards. An edge in `known` may drop; one that no longer does is reported, so the list
 * only shrinks. So may one whose courses either side of the drop pass a card both draw on opposite sides
 * (`passesRoundCard`), where frames hold courses and cards; a listed edge every drop of which that covers is reported
 * too.
 */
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
  // Edges with a drop the round-card exception doesn't cover.
  const uncovered = new Set<string>()
  for (const frame of frames) {
    const drawn = new Map(frame.edges.map(edge => [identity(edge), edge.opacity]))
    for (const {key, edge} of kept) {
      const opacity = drawn.get(key) ?? 0
      if (opacity >= fullyDrawn) continue
      dropping.add(edge.id)
      if (passesRoundCard(edge.id, frames, frame.progress)) continue
      uncovered.add(edge.id)
      if (!Object.hasOwn(known, edge.id)) {
        failures.push(`${frame.progress}: dropped edge ${edge.id} (${edge.from} → ${edge.to}) at opacity ${opacity.toFixed(3)}`)
      }
    }
  }
  for (const id of Object.keys(known)) {
    if (!dropping.has(id)) failures.push(`known drop ${id} is drawn in full throughout: take it off known-fades.json`)
    else if (!uncovered.has(id)) {
      failures.push(`known drop ${id} passes a card on opposite sides: take it off known-fades.json`)
    }
  }
  return failures
}

/**
 * Checks a dense scrub (forward then backward over the same values): no
 * per-frame issues, the same framing throughout, neutral endpoints, the
 * same frame at a progress whichever way it was reached.
 */
export function scrubFailures(frames: readonly FrameMeasurement[]): string[] {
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
        .map(card => JSON.stringify([card.id, card.opacity.toFixed(3), ...Object.values(card.box).map(value => value.toFixed(1))]))
        .toSorted(),
    )
    const previous = seen.get(frame.progress)
    if (previous !== undefined && previous !== geometry) failures.push(`${frame.progress}: frame differs between directions`)
    seen.set(frame.progress, geometry)
  }
  return failures
}
