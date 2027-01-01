// Cards keep apart at rest, and a moving card passes over others only drawn on top
// (docs/guides/renderer-kit-scope-switches.md#a-moving-card-passes-over-the-others-on-top).

/** Pixels two boxes must overlap by on both axes to overlap: less is a shared edge, or rounding. */
const overlapSlack = 1

/** Pixels a card must be carried from where it rests, both of its edges on an axis moving the same way, to be moving. */
const movingSlack = 0.5

/** A card as `stackingFailures` reads it: `measureFrame`'s, or any renderer's own with the same fields. */
export interface StackedCard {
  id: string
  /** What identifies it from frame to frame, where its `id` doesn't (a synthetic card has none): its `id` unless set. */
  key?: string
  /** CSS px in the drawing's own coordinates, which scrolling never moves. */
  box: {left: number; top: number; right: number; bottom: number}
  /** Where it is painted among the frame's cards: a higher `order` is drawn over a lower. */
  order: number
  /**
   * Whether a view change carries it out of a fold's card or into one (`data-fold-travel`). Such a card is present at
   * one end only yet travels, which the rule doesn't settle, so it is exempt from stacking until it is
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

/** What identifies a card from frame to frame: its `key`, else its ID. */
const keyOf = (card: StackedCard) => card.key ?? card.id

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
 * A moving card may pass over other cards only drawn on top. `frames` are one or more moves' frames in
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
    if (resting[index]) last = new Map(frame.cards.map(card => [keyOf(card), onScreen(frame, card)]))
    restsBefore.push(last)
  }
  const restsAfter: (Map<string, Box> | undefined)[] = []
  last = undefined
  for (const [index, frame] of [...frames.entries()].toReversed()) {
    if (resting[index]) last = new Map(frame.cards.map(card => [keyOf(card), onScreen(frame, card)]))
    restsAfter[index] = last
  }
  // Where each frame draws each card on screen, by key.
  const placed = frames.map(frame => new Map(frame.cards.map(card => [keyOf(card), onScreen(frame, card)])))
  // A card present at both ends of the move is moving when it is away from both, or on its way: carried since the frame
  // before or until the frame after (a card passing back through where it rests is still moving).
  const moving = (index: number, card: StackedCard) => {
    const key = keyOf(card),
      box = placed[index]?.get(key),
      before = restsBefore[index],
      after = restsAfter[index]
    const near = (other: number, at: Box) => {
      const there = placed[other]?.get(key)
      return there !== undefined && awayFrom(at, there)
    }
    if (box === undefined || before?.has(key) !== true || after?.has(key) !== true) return false
    else if (awayFrom(box, before.get(key)) && awayFrom(box, after.get(key))) return true
    else return near(index - 1, box) || near(index + 1, box)
  }
  // The frames between two at rest are one move: the cards that move at any point in it, by move.
  const moveOf: number[] = []
  const travelers: Set<string>[] = []
  for (const [index, frame] of frames.entries()) {
    if (resting[index] || !travelers.length) travelers.push(new Set())
    moveOf.push(travelers.length - 1)
    for (const card of frame.cards) if (!resting[index] && moving(index, card)) travelers.at(-1)?.add(keyOf(card))
  }
  // Which of two cards that move is on top in the move under way, by pair: it never changes until the next frame at rest.
  let onTop = new Map<string, string>()
  for (const [index, frame] of frames.entries()) {
    if (resting[index]) onTop = new Map()
    const moved = travelers[moveOf[index] ?? 0] ?? new Set<string>()
    for (const [i, a] of frame.cards.entries()) {
      for (const b of frame.cards.slice(i + 1)) {
        const [under, over] = a.order < b.order ? [a, b] : [b, a]
        // Two cards that move keep their order for the whole move: before they meet, after one lands, or one after another.
        if (!resting[index] && moved.has(keyOf(a)) && moved.has(keyOf(b))) {
          const pair = JSON.stringify([keyOf(a), keyOf(b)].toSorted())
          const top = onTop.get(pair)
          if (top !== undefined && top !== keyOf(over)) {
            failures.push(`${labelOf(frame)}: ${under.id} and ${over.id} change places on top mid-move`)
          }
          onTop.set(pair, keyOf(over))
        }
        if (a.foldTravel === true || b.foldTravel === true || !overlaps(a.box, b.box)) continue
        if (resting[index]) failures.push(`${labelOf(frame)}: cards overlap at rest: ${under.id} / ${over.id}`)
        else if (!moving(index, over)) failures.push(`${labelOf(frame)}: ${over.id} is drawn over ${under.id} without moving`)
      }
    }
  }
  return failures
}
