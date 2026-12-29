import type {EdgeMeasurement} from './edges.js'
import type {FrameMeasurement} from './frame.js'

/** An edge drawn at least this opaque is drawn in full. */
const fullyDrawn = 0.999

/** How near a step, in progress, a frame is the frame held there. */
const heldWithin = 1e-6

/** Pixels two boxes must overlap by on both axes to overlap: less is a shared edge, or rounding. */
const overlapSlack = 1

/** Pixels a card must be carried from where it rests, both of its edges on an axis moving the same way, to be moving. */
const movingSlack = 0.5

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

/** A card as `stackingFailures` reads it: `measureFrame`'s, or any renderer's own with the same fields. */
export interface StackedCard {
  id: string
  /** CSS px in the drawing's own coordinates, which scrolling never moves. */
  box: {left: number; top: number; right: number; bottom: number}
  /** Where it is painted among the frame's cards: a higher `order` is drawn over a lower. */
  order: number
  /**
   * Whether a view change carries it out of a fold's card or into one (`data-fold-travel`). Such a card is present at
   * one end only yet travels, which 0114 doesn't settle, so it is exempt from stacking until it is
   * (https://github.com/githubnext/projections/issues/1992).
   */
  foldTravel?: boolean
}

/** A frame of a move, as `stackingFailures` reads it: its visible cards, and what to call it in a failure. */
export interface StackedFrame {
  progress: number
  cards: readonly StackedCard[]
  /** Where its cards' boxes are on screen, moved by this (`FrameMeasurement.offset`): none unless set. */
  offset?: {left: number; top: number}
  /** What a failure calls the frame: its progress unless set (a scope switch's step, say). */
  label?: string
}

type Box = StackedCard['box']

/** Where a frame draws a card on screen: its box moved by the frame's offset. */
const onScreen = (frame: StackedFrame, card: StackedCard): Box => {
  const {left, top} = frame.offset ?? {left: 0, top: 0}
  return {left: card.box.left + left, top: card.box.top + top, right: card.box.right + left, bottom: card.box.bottom + top}
}

const overlaps = (a: Box, b: Box) =>
  Math.min(a.right, b.right) - Math.max(a.left, b.left) > overlapSlack &&
  Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top) > overlapSlack

/** How far one edge pair is carried along an axis: both edges moving the same way, by the lesser; a card that only grows is carried nowhere. */
const carried = (from: readonly [number, number], to: readonly [number, number]) => {
  const near = to[0] - from[0],
    far = to[1] - from[1]
  if (Math.sign(near) !== Math.sign(far)) return 0
  return Math.min(Math.abs(near), Math.abs(far))
}

/** Whether a card drawn at `box` has left `rest`, the box it rests in: carried away from it on either axis. */
const awayFrom = (box: Box, rest: Box | undefined) =>
  rest === undefined ||
  Math.max(carried([rest.left, rest.right], [box.left, box.right]), carried([rest.top, rest.bottom], [box.top, box.bottom])) > movingSlack

/**
 * Decision 0114: a moving card may pass over other cards only drawn on top. `frames` are one or more moves' frames in
 * the order they play (a comparison's by progress, a scope switch's step by step), with their visible cards; `rest`
 * says which are at rest (either end of a comparison, a held step, a scope's settled layout), and the frames between
 * two at rest are one move.
 *
 * - At rest, no two cards overlap.
 * - In a move, a card is moving when it is away from where it rests on both sides of the move: carried, not grown in
 *   place, and present at both (one that enters or leaves fades where it is). Two cards that overlap fail unless the
 *   one drawn on top is moving.
 * - Two moving cards that overlap keep their stacking order for the whole move.
 *
 * A card opening out of a fold's card or folding into one (`foldTravel`) is exempt for now.
 */
export function stackingFailures(frames: readonly StackedFrame[], rest: (frame: StackedFrame, index: number) => boolean): string[] {
  const failures: string[] = []
  const labelOf = (frame: StackedFrame) => frame.label ?? String(frame.progress)
  const resting = frames.map((frame, index) => rest(frame, index))
  // The cards of the nearest frame at rest on either side of each frame, by ID.
  const restsBefore: (Map<string, Box> | undefined)[] = []
  let last: Map<string, Box> | undefined
  for (const [index, frame] of frames.entries()) {
    if (resting[index]) last = new Map(frame.cards.map(card => [card.id, onScreen(frame, card)]))
    restsBefore.push(last)
  }
  const restsAfter: (Map<string, Box> | undefined)[] = []
  last = undefined
  for (const [index, frame] of [...frames.entries()].toReversed()) {
    if (resting[index]) last = new Map(frame.cards.map(card => [card.id, onScreen(frame, card)]))
    restsAfter[index] = last
  }
  // Which of two moving cards is on top in the move under way, by pair: it never changes until the next frame at rest.
  let onTop = new Map<string, string>()
  for (const [index, frame] of frames.entries()) {
    if (resting[index]) onTop = new Map()
    const before = restsBefore[index],
      after = restsAfter[index]
    const moving = (card: StackedCard) =>
      before?.has(card.id) === true &&
      after?.has(card.id) === true &&
      awayFrom(onScreen(frame, card), before.get(card.id)) &&
      awayFrom(onScreen(frame, card), after.get(card.id))
    for (const [i, a] of frame.cards.entries()) {
      for (const b of frame.cards.slice(i + 1)) {
        if (a.foldTravel === true || b.foldTravel === true || !overlaps(a.box, b.box)) continue
        const [under, over] = a.order < b.order ? [a, b] : [b, a]
        if (resting[index]) failures.push(`${labelOf(frame)}: cards overlap at rest: ${under.id} / ${over.id}`)
        else if (!moving(over)) failures.push(`${labelOf(frame)}: ${over.id} is drawn over ${under.id} without moving`)
        else if (moving(under)) {
          const pair = JSON.stringify([a.id, b.id].toSorted())
          const top = onTop.get(pair)
          if (top !== undefined && top !== over.id) {
            failures.push(`${labelOf(frame)}: ${under.id} and ${over.id} change places on top mid-move`)
          }
          onTop.set(pair, over.id)
        }
      }
    }
  }
  return failures
}
