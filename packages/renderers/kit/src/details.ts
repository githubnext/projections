// A renderer's own details of a selected item (`MountOptions.details`), built from both sides of its row in the kit's
// one change vocabulary: lines added, removed or reworded (`listDiff`), passages reworded, values changed.
import type {DetailsField, DetailsLine, DetailsPassage} from '@githubnext/projections-renderer-sdk/protocol'
import {listDiff} from './diff/list-diff.js'

/**
 * One value of a selected row's item on each side that has the item (`sidesOf`): `before` and `after` are the value on
 * each side (undefined where that side's item lacks it), and `both` says whether both sides have the item at all. An
 * item added or removed whole has one side: it says its change itself, so its details mark nothing in it.
 */
export interface DetailSides<T> {
  /** The value on Before's side, if its item has it. */
  before?: T | undefined
  /** The value on After's side, if its item has it. */
  after?: T | undefined
  /** Whether both sides have the item (a modified or unchanged row, or an extraction's). */
  both: boolean
}

/**
 * A value of a row's item on each side (`DetailSides`), read with `pick` from the item each side has. An extraction's
 * row has the same item on both sides, so nothing in its details is marked changed.
 */
export function sidesOf<I, T>(row: {before?: I | undefined; after?: I | undefined}, pick: (item: I) => T | undefined): DetailSides<T> {
  return {
    before: row.before === undefined ? undefined : pick(row.before),
    after: row.after === undefined ? undefined : pick(row.after),
    both: row.before !== undefined && row.after !== undefined,
  }
}

/** A `listDiff` step's change, as a details line says it; `undefined` for an item both lists have. */
const lineChanges = {same: undefined, added: 'added', removed: 'removed', modified: 'modified'} as const

/**
 * A list of prose lines (a rule's clauses, its examples) as details lines. Where both sides have the item, Before's and
 * After's lines in reading order: a line only one side has `added` or `removed`, and a line reworded paired with its old
 * wording (`modified`, `before`), as `listDiff` pairs them; a side whose item lacks the list has none. An item added or
 * removed whole lists its lines as they are, unmarked.
 */
export function detailLines({before, after, both}: DetailSides<readonly string[]>): DetailsLine[] {
  if (!both) return (after ?? before ?? []).map(text => ({type: 'line', text}))
  return listDiff(before ?? [], after ?? []).map(item => {
    const change = lineChanges[item.op]
    return {
      type: 'line',
      text: item.text,
      ...(change ? {change} : {}),
      ...(item.was === undefined ? {} : {before: item.was}),
    }
  })
}

/**
 * A passage of prose (a prompt, a description) as a details passage: After's wording, or Before's where After has none,
 * with Before's too when both have it and it differs, which hosts show as a word diff. `undefined` when neither has it.
 */
export function detailPassage({before, after}: DetailSides<string>): DetailsPassage | undefined {
  const text = after ?? before
  if (text === undefined) return undefined
  return {type: 'passage', text, ...(before !== undefined && after !== undefined && before !== after ? {before} : {})}
}

/**
 * A named value (a model, a threshold) as a details field: its value as After has it (Before's where After lacks it),
 * and where both sides have the item, `added` or `removed` when only one has the value, `modified` with its old value
 * when they differ. Values are text; `font: 'code'` sets one in the code font. `undefined` when neither has it.
 */
export function detailField(label: string, {before, after, both}: DetailSides<string>, font?: 'text' | 'code'): DetailsField | undefined {
  const value = after ?? before
  if (value === undefined) return undefined
  const field: DetailsField = {type: 'field', label, value, ...(font ? {font} : {})}
  if (!both || before === after) return field
  if (before === undefined) return {...field, change: 'added'}
  if (after === undefined) return {...field, change: 'removed'}
  return {...field, change: 'modified', before}
}
