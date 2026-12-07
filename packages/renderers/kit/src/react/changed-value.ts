// Which parts show what changed in their item (the SDK's `changedValue`), for the `changes-shown` check.
import {changedValue} from '@githubnext/projections-renderer-sdk/presentation'
import {classifyChange, type ChangeClassification, type Pane} from '../emphasis.js'

/**
 * The attributes of a value marked with its own change (`ValueMark`, a `Fact`, a `Chip`): in the diff, one that arrives
 * or leaves is a member its list gained or lost, which says what changed. A held pane shows one revision, so nothing.
 */
export function memberMark(change: ChangeClassification, pane: Pane | undefined): Partial<typeof changedValue> {
  return !pane && (change === 'added' || change === 'removed') ? changedValue : {}
}

/**
 * `memberMark` for a card's diff mark (`EntityCard` `mark`): a card that arrives or leaves is a member its container
 * (a group, a list of cards) gained or lost.
 */
export function cardMemberMark(
  mark: ChangeClassification | Parameters<typeof classifyChange>[0] | undefined,
  pane: Pane | undefined,
): Partial<typeof changedValue> {
  if (mark === undefined) return {}
  return memberMark(typeof mark === 'string' ? mark : classifyChange(mark), pane)
}
