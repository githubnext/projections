// The schema layout's mode policy: which arrangement a schema takes at the frame's width, and how wide its cards are.
import {schemaMetrics} from './schema.js'

/** How a schema's cards are arranged (`layoutPlan`), and how wide they are. */
export type LayoutPlan =
  /** Ranked columns, from referenced (principal) tables on the left to dependent tables on the right. */
  | {mode: 'columns'; cardWidth: number}
  /** One column of cards, its links in lanes along a left gutter `gutter` wide. */
  | {mode: 'stack'; cardWidth: number; gutter: number}

/** What a schema asks of the frame's width, as `layoutPlan` reads it. */
export interface LayoutDemand {
  /** How many ranks its tables take (`layerDepths`), across every stage. */
  ranks: number
  /** The width its widest card needs to show its text on one line. */
  need: number
  /** How many lanes its links take when stacked (`laneAssignments`); read only when a stack is considered. */
  lanes: () => number
}

/**
 * A card's width in ranked columns: what its widest text needs on one line, never narrower than the usual card
 * (`maxCard`) nor wider than `maxContentCard`, and never more than each rank's share of the frame.
 */
export function columnCardWidth(available: number, ranks: number, need: number): number {
  const {rankGap, maxCard, maxContentCard} = schemaMetrics
  const share = Math.floor((available - (ranks - 1) * rankGap) / ranks)
  return Math.min(share, Math.max(maxCard, Math.min(need, maxContentCard)))
}

/**
 * A card's width in a stack: what its widest text needs on one line, never narrower than the usual stacked card
 * (`maxStackedCard`) nor wider than `maxContentCard`, and never wider than the frame beside the gutter, down to the
 * narrowest card (`minCard`).
 */
export function stackCardWidth(available: number, gutter: number, need: number): number {
  const {minCard, maxStackedCard, maxContentCard} = schemaMetrics
  return Math.max(minCard, Math.min(Math.max(maxStackedCard, Math.min(need, maxContentCard)), Math.floor(available - gutter)))
}

/** The gutter a stack's links take: its lanes and the innermost lane's distance from the cards; none without links. */
export function stackGutter(lanes: number): number {
  return lanes ? schemaMetrics.gutterPad + lanes * schemaMetrics.lane : 0
}

/** Whether every rank fits the frame's width side by side, at the narrowest card with the gap between ranks. */
export function ranksFit(available: number, ranks: number): boolean {
  const {rankGap, minCard} = schemaMetrics
  return ranks * minCard + (ranks - 1) * rankGap <= available
}

/**
 * The layout's mode policy, its rules in order:
 *
 * 1. **Ranked columns** when every rank fits the frame's width (`ranksFit`), cards `columnCardWidth` wide.
 * 2. **Stack** otherwise: one column of cards, `stackCardWidth` wide, beside a gutter of link lanes (`stackGutter`).
 *
 * Every stage of a comparison takes the same plan, so they share a frame of reference.
 */
export function layoutPlan(available: number, demand: LayoutDemand): LayoutPlan {
  if (ranksFit(available, demand.ranks)) return {mode: 'columns', cardWidth: columnCardWidth(available, demand.ranks, demand.need)}
  const gutter = stackGutter(demand.lanes())
  return {mode: 'stack', cardWidth: stackCardWidth(available, gutter, demand.need), gutter}
}
