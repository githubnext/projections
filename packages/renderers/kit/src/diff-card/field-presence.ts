// How a diff card lays out a field's change by the field presence rule (`fieldStatus`): a field both revisions have as
// its old value, an arrow and its new value; a field only one has as that one value alone.

import {fieldLineValues, type FieldLine} from '../diff/lines.js'
import {wrapCut, wrapText} from '../wrap.js'
import {diffCardMetrics} from './metrics.js'
import {transitionText} from './transition.js'

/** The tone a field only one revision has is drawn in: new where it was added, struck where it was removed. */
export const presenceTone = {added: 'now', removed: 'was'} as const

/**
 * Characters a field's change takes on one line: its transition, `old → new` (see `transitionOnOneLine`), or the one
 * value a field only one revision has.
 */
export function fieldValueLength(field: Pick<FieldLine, 'before' | 'after'>): number {
  const values = fieldLineValues(field)
  if (values.status === 'modified') return transitionText(values.before, values.after).length
  return values.value.length
}

/**
 * The width a phrased field's lead takes on one line (`FieldLine.phrase`): `key` as an identifier, then the phrase as
 * words with a space either side (`@acme/web requires `), at `mono` and `prose` advances.
 */
export function phrasedLeadWidth(field: Pick<FieldLine, 'key' | 'phrase'>, mono: number, prose: number): number {
  return field.key.length * mono + (field.phrase === undefined ? 0 : (field.phrase.length + 2) * prose)
}

/**
 * A field only one revision has, as the lines a card draws its one value on: wrapped at `room` characters onto at most
 * `valueLineLimit` lines, the last ending in `…` when it is cut. `cut` says whether it was, so the card's tooltip has the
 * value whole.
 */
export function presenceLines(value: string, room: number): {parts: string[]; cut: boolean} {
  const limit = diffCardMetrics.valueLineLimit
  const lines = wrapText(value, room)
  if (lines.length <= limit) return {parts: lines, cut: wrapCut(value, lines)}
  const kept = lines.slice(0, limit)
  kept[limit - 1] = `${kept[limit - 1]?.slice(0, -1) ?? ''}…`
  return {parts: kept, cut: true}
}

/**
 * The room before a listed member for its sign, two characters of the card's code font: the change's icon is drawn
 * there (`DiffCardLines`), never a text `+` or `−` (packages/renderers/README.md#change-marks).
 */
export const memberSignRoom = '\u00a0\u00a0'
/** The change a listed member's sign stands for: added for one the change added (`now`), else removed. */
export const memberSign = (tone: string | undefined): 'added' | 'removed' => (tone === 'now' ? 'added' : 'removed')
