// Brackets: keys between two namespaces' cards in one column (`groups.ts`), which loop out right of their column.
import {sTurn} from '@githubnext/projections-renderer-kit'
import {linkRadius, selfLoop, selfLoopClearance} from './constants.js'
import {schemaMetrics, type SchemaLayoutMode, type SchemaLink, type SchemaPoint} from './schema.js'
import type {FrameLink} from './frame.js'

/**
 * A bracket: a key between two cards of one column (two namespaces' tables, each ranked by its own keys), which loops out
 * right of them. Its upright runs in the gap right of the column among the S's that cross it, so it takes a track there
 * as they do: it is drawn as one of them, from the gap's far side at its dependent row to its principal row
 * (`bracketRun`), and its upright stands where that S's would (`bracketX`). A self link isn't one: it keeps its loop.
 */
export const isBracket = (link: Pick<SchemaLink, 'dependent' | 'principal'>, sides: FrameLink['sides'], mode: SchemaLayoutMode) =>
  mode === 'columns' && link.dependent !== link.principal && sides[0] === sides[1]

/** The S a bracket's upright shares its gap's tracks as, from its dependent port `start` to its principal port `end`. */
export function bracketRun(start: SchemaPoint, end: SchemaPoint) {
  return {start: {x: start.x + schemaMetrics.rankGap, y: start.y}, end, axis: {x: -1, y: 0}}
}

/** Where a bracket's upright stands, on `track` (`linkTracks`): where its S's run would. */
export function bracketX(start: SchemaPoint, end: SchemaPoint, track: number): number {
  const run = bracketRun(start, end)
  const turn = sTurn(run.start, run.end, run.axis, {lead: true, radius: linkRadius, track})
  return turn ? run.start.x - turn.middle : start.x + selfLoop
}

/** Extra width right of the cards a schema's loops take in columns: a bracket's, in the last column, up to a gap's. */
export function loopRoom(selfLinks: boolean, grouped: boolean): number {
  if (grouped) return schemaMetrics.rankGap
  if (selfLinks) return selfLoop + selfLoopClearance
  return 0
}
