// Cards keep apart at rest; while a move carries them they may overlap, each drawn at one depth with its links
// (docs/guides/renderer-kit-scope-switches.md#a-card-and-its-links-share-one-depth, `measureDepth`).

/** Pixels two boxes must overlap by on both axes to overlap: less is a shared edge, or rounding. */
const overlapSlack = 1

/** A card as `stackingFailures` reads it: `measureFrame`'s, or any renderer's own with the same fields. */
export interface StackedCard {
  id: string
  /** What identifies it from frame to frame, where its `id` doesn't (a synthetic card has none): its `id` unless set. */
  key?: string
  /** CSS px in the drawing's own coordinates, which scrolling never moves. */
  box: {left: number; top: number; right: number; bottom: number}
  /** Where it is painted among the frame's cards: a higher `order` is drawn over a lower. */
  order: number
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

const overlaps = (a: Box, b: Box) =>
  Math.min(a.right, b.right) - Math.max(a.left, b.left) > overlapSlack &&
  Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top) > overlapSlack

/**
 * Cards keep apart at rest: `frames` are one or more moves' frames in the order they play (a comparison's by progress, a
 * scope switch's step by step), with their visible cards, and `rest` says which are at rest (either end of a
 * comparison, a held step, a scope's settled layout). In those no two cards overlap. Between them, while a move carries
 * them, cards may overlap: which is drawn over which is the depth rule's (`measureDepth`).
 */
export function stackingFailures(frames: readonly StackedFrame[], rest: (frame: StackedFrame, index: number) => boolean): string[] {
  const failures: string[] = []
  for (const [index, frame] of frames.entries()) {
    if (!rest(frame, index)) continue
    for (const [i, a] of frame.cards.entries()) {
      for (const b of frame.cards.slice(i + 1)) {
        if (!overlaps(a.box, b.box)) continue
        const [under, over] = a.order < b.order ? [a, b] : [b, a]
        failures.push(`${frame.label ?? String(frame.progress)}: cards overlap at rest: ${under.id} / ${over.id}`)
      }
    }
  }
  return failures
}
