// The graph canvas's edge labels in each frame: placed against what it draws, and settled once for a move between
// views, so none blinks out and back, and each pill travels with its arrow, as the cards move.
import {useLayoutEffect, useRef} from 'react'
import type {GraphFrame, GraphTransition} from '../../graph-transition.js'
import {
  labelLinks,
  moveLabels,
  pillShares,
  transitionHidden,
  type LabelContext,
  type LabelledLinks,
  type MoveLabels,
} from './labelled-links.js'
import type {DrawnLink} from './graph-link.js'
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
  context: Omit<LabelContext, 'hidden' | 'kept' | 'pinned' | 'frame'>
}

/**
 * The labels to draw (`labelLinks`). While animated, a label with no room at either end is left out throughout (the
 * diff is one layout). While the view moves to a new one, each label is settled from where the move lands too
 * (`moveLabels`): left out throughout, or drawn throughout on one arrow, its pill carried from where it sat at rest to
 * where it lands, `mix` of the way along its arrow; and pills may reach past the new view's bounds with the cards.
 */
export function useCanvasLabels(input: CanvasLabelsInput): LabelledLinks {
  const {labelled, diff, transition, target, leaving, mix, links, drawing, labelsIn, frame, context} = input
  // Where each pill sat along its arrow in the last render committed at rest (`pillShares`): a move carries each from
  // there. Kept past a commit, since a render that brings a new layout draws it at rest once before its move starts,
  // and React may discard such a render.
  const atRest = useRef<ReadonlyMap<string, number>>(new Map())
  const placing = {...context, frame: leaving ? undefined : frame}
  const ends = {comparing: context.comparing, model: context.model, borders: context.borders, frame: placing.frame, drawing, labelsIn}
  const stepped = labelled && !diff ? transitionHidden(transition, ends) : undefined
  const settled = labelled && leaving ? moveLabels(leaving, target, ends) : undefined
  const hidden = settled ? new Set([...(stepped ?? []), ...settled.hidden]) : stepped
  const labels = labelLinks(links, {
    ...placing,
    hidden,
    kept: settled?.kept,
    // eslint-disable-next-line react-hooks/refs -- the pills of the last render committed at rest, which a move starts from
    pinned: settled && pinnedShares(settled, mix, atRest.current),
  })
  const resting = leaving ? undefined : pillShares(labels)
  useLayoutEffect(() => {
    if (resting) atRest.current = resting
  })
  return labels
}

/**
 * How far along its arrow each label a move keeps is drawn, `mix` of the way through the move (`MoveLabels.along`):
 * from where its pill sat at rest as the move started (`rested`, else where the move's first frame places it) to where
 * it sits as it lands, so it travels with its arrow.
 */
function pinnedShares(settled: MoveLabels, mix: number, rested: ReadonlyMap<string, number>): Map<string, number> {
  const pinned = new Map<string, number>()
  for (const [key, along] of settled.along) {
    const [from, to] = [rested.get(key) ?? along.from, along.to]
    const share = from === undefined || to === undefined ? (to ?? from) : from + (to - from) * mix
    if (share !== undefined) pinned.set(key, share)
  }
  return pinned
}
