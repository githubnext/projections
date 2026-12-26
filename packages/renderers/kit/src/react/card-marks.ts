// How a kit card marks its change (`EntityCard`, a fold's `GridFoldCard`): the same in every comparison mode.
import {isChanged, paneShows, type ChangeClassification, type Pane} from '../emphasis.js'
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

/**
 * Where a card states its change (`EntityCard` `statusPlacement`), given it has one to state (in a comparison): `foot`,
 * the band across its foot; `name`, the status cell in its name row, reserved on every card while a transition plays
 * and in the diff (`mark`) only on a changed card; or nowhere: each the change it states there. `inName` says the card
 * is drawn neutral for it.
 */
export function statusSpots(
  change: StatusChange | undefined,
  placement: 'footer' | 'name',
  mark: ChangeClassification | StatusChange | undefined,
): {foot?: StatusChange; name?: StatusChange; inName: boolean} {
  if (!change) return {inName: false}
  if (placement === 'footer') return {foot: change, inName: false}
  return {...(mark === undefined || isChanged(change) ? {name: change} : {}), inName: true}
}
