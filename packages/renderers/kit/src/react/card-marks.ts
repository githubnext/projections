// How a kit card marks its change (`EntityCard`, a fold's `GridFoldCard`): the same in every comparison mode.
import {paneShows, type ChangeClassification, type Pane} from '../emphasis.js'
import type {StatusChange} from '../svg-status.js'

/**
 * The change a card marks as a region, and the emphasis its footer states it at. In the diff, its `mark`; otherwise its
 * change while emphasized (none at a transition's endpoints, where it is drawn as an unchanged card), and in a held pane
 * only a change on that pane's side, whose footer then says nothing (its room stays reserved).
 */
export function cardMarks<M extends ChangeClassification | StatusChange>(
  change: StatusChange | undefined,
  mark: M | undefined,
  emphasis: number,
  pane: Pane | undefined,
): {region: M | StatusChange | undefined; footerEmphasis: number} {
  if (mark !== undefined) return {region: mark, footerEmphasis: emphasis}
  if (!change) return {region: undefined, footerEmphasis: emphasis}
  const shown = paneShows(change, pane)
  return {region: shown && emphasis > 0 ? change : undefined, footerEmphasis: shown ? emphasis : 0}
}
