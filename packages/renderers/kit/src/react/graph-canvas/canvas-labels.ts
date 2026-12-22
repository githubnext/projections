// The graph canvas's edge labels in each frame: placed against what it draws, and settled once for a move between
// views, so none blinks out and back, and each pill travels with its arrow, as the cards move.
import {useLayoutEffect, useRef} from 'react'
import type {GraphFrame, GraphTransition} from '../../graph-transition.js'
import {
  labelLinks,
  moveLabels,
  pillShares,
  transitionHidden,
  transitionHung,
  type LabelContext,
  type LabelledLinks,
  type MoveLabels,
} from './labelled-links.js'
import type {DrawnLink} from './graph-link.js'
import type {PillAlong} from '../../graph-canvas/edge-label-placement.js'
import type {Drawing} from './drawing.js'

/** What `useCanvasLabels` reads of the canvas. */
export interface CanvasLabelsInput {
  /** Whether the canvas labels any pair (`labelledPairs`). */
  labelled: boolean
  /** Whether the diff is drawn, one layout, rather than an animated drawing. */
  diff: boolean
  transition: GraphTransition
  /** The frame the canvas lands on. */
  target: GraphFrame
  /** While the view moves to a new one, the frame it moves from (`useViewChange`), and how far along it is. */
  leaving: GraphFrame | undefined
  mix: number
  /** The links drawn in this frame. */
  links: readonly DrawnLink[]
  /** How each relationship is drawn, and the labels of each side's entities, for the move's ends. */
  drawing: Drawing
  labelsIn: Parameters<typeof transitionHidden>[1]['labelsIn']
  /** The drawing's bounds, which a pill lies inside at rest. */
  frame: NonNullable<LabelContext['frame']>
  /** The rest of what placing labels reads (`LabelContext`). */
  context: Omit<LabelContext, 'hidden' | 'kept' | 'pinned' | 'frame' | 'hung'>
}

/** Where each pill was drawn along its arrow in the last committed render (`pillShares`), and whether it moved. */
interface DrawnShares {
  moving: boolean
  shares: ReadonlyMap<string, PillAlong>
}

/**
 * The labels to draw (`labelLinks`). While animated, a label with no room at either end is left out throughout (the
 * diff is one layout). While the view moves to a new one, each label is settled from where the move lands too
 * (`moveLabels`), within the bounds a pill keeps to at rest: left out throughout, or drawn throughout on one arrow, its
 * pill carried from where it was drawn as the move started to where it lands, `mix` of the way along its arrow; and
 * pills in the frames between may reach past the view's bounds with the cards.
 */
export function useCanvasLabels(input: CanvasLabelsInput): LabelledLinks {
  const {labelled, diff, transition, target, leaving, mix, links, drawing, labelsIn, frame, context} = input
  // Where each pill sat along its arrow in the last render committed at rest, and in the last committed at all: a move
  // carries each from where it was drawn as it starts, at rest or partway through a move it interrupts. Kept past a
  // commit, since a render that brings a new layout draws it at rest once before its move starts, and React may
  // discard such a render.
  const atRest = useRef<ReadonlyMap<string, PillAlong>>(new Map())
  const drawn = useRef<DrawnShares>({moving: false, shares: new Map()})
  // Where the move under way started, by the frame it leaves: what its pills travel from.
  const origin = useRef<{from: GraphFrame; shares: ReadonlyMap<string, PillAlong>}>(undefined)
  const placing = {...context, frame: leaving ? undefined : frame}
  const ends = {comparing: context.comparing, model: context.model, borders: context.borders, frame, drawing, labelsIn}
  const stepped = labelled && !diff ? transitionHidden(transition, ends) : undefined
  const settled = labelled && leaving ? moveLabels(leaving, target, ends) : undefined
  /* eslint-disable react-hooks/refs -- the pills drawn as this move started, which it settles and carries from */
  const starts = leaving && (origin.current?.from === leaving ? origin.current.shares : startShares(drawn.current, atRest.current))
  const kept = settled && starts && keptFrom(settled, starts)
  const hidden = settled ? new Set([...(stepped ?? []), ...settled.hidden, ...[...settled.kept].filter(key => !kept?.has(key))]) : stepped
  // While it plays, a label hung at either end hangs wherever it can; a move carries each pill as it is (`pinned`).
  const hung = labelled && !diff && !leaving ? transitionHung(transition, ends) : undefined
  const labels = labelLinks(links, {...placing, hidden, kept, hung, pinned: settled && starts && pinnedShares(settled, mix, starts)})
  /* eslint-enable react-hooks/refs */
  const shares = pillShares(labels)
  useLayoutEffect(() => {
    if (leaving && starts && origin.current?.from !== leaving) origin.current = {from: leaving, shares: starts}
    if (!leaving) atRest.current = shares
    drawn.current = {moving: leaving !== undefined, shares}
  })
  return labels
}

/** Where a move's pills start: where the last committed render drew them, partway through a move, else at rest. */
function startShares(last: DrawnShares, rested: ReadonlyMap<string, PillAlong>): ReadonlyMap<string, PillAlong> {
  return last.moving ? last.shares : rested
}

/**
 * The labels a move draws throughout (`MoveLabels.kept`): those placed where it lands, and those drawn as it started
 * (`starts`) that it doesn't leave out. One its first frame could place but the view didn't draw stays out, so it
 * doesn't appear for the move alone.
 */
function keptFrom(settled: MoveLabels, starts: ReadonlyMap<string, PillAlong>): Set<string> {
  return new Set([...settled.kept].filter(key => settled.landed.has(key) || starts.has(key)))
}

/**
 * Where along its arrow each label a move keeps is drawn, `mix` of the way through the move (`MoveLabels.along`): from
 * where its pill was drawn as the move started (`starts`, else where the move's first frame places it) to where it sits
 * as it lands, so it travels with its arrow; and from how far it hung off its arrow to how far it hangs as it lands, so
 * a pill centered at one end and hung from its first letter at the other slides across rather than hopping.
 */
function pinnedShares(settled: MoveLabels, mix: number, starts: ReadonlyMap<string, PillAlong>): Map<string, PillAlong> {
  const pinned = new Map<string, PillAlong>()
  const between = (a: number, b: number) => a + (b - a) * mix
  for (const [key, along] of settled.along) {
    const [from, to] = [starts.get(key) ?? along.from, along.to]
    const pill = from && to ? {share: between(from.share, to.share), hang: between(from.hang, to.hang)} : (to ?? from)
    if (pill) pinned.set(key, pill)
  }
  return pinned
}
