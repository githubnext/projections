// A relationship's changes as text lines, as `fieldLines` gives an entity's.
import type {Relationship} from '@githubnext/projections-schemas'
import {sameValue} from './fields.js'
import {formatValue, listMembers, type FieldLine} from './lines.js'

/**
 * A relationship's changes between two versions as text lines, as `fieldLines` gives an entity's: its label, its kind,
 * then each `data` field by name (or only `fields`, in that order), values verbatim (`formatValue`), and a list of
 * strings, numbers or booleans with the members it gained and lost (`listMembers`). A relationship that only moved
 * between items (its ends changed) has none: the diff draws its old and new routes instead. A label that only repeats
 * a data field's change (a dependency labelled with its version range) is left to that field.
 */
export function relationshipLines(
  row: {before?: Relationship | undefined; after?: Relationship | undefined},
  options: {fields?: readonly string[]; exclude?: readonly string[]} = {},
): FieldLine[] {
  const {before, after} = row
  if (!before || !after) return []
  const exclude = new Set(options.exclude ?? [])
  const keys = options.fields ?? [
    'label',
    'kind',
    ...[...new Set([...Object.keys(before.data ?? {}), ...Object.keys(after.data ?? {})])].toSorted(),
  ]
  const value = (relationship: Relationship, key: string): unknown =>
    key === 'label' || key === 'kind' ? relationship[key] : relationship.data?.[key]
  const lines = keys
    .filter(key => !exclude.has(key) && !sameValue(value(before, key), value(after, key)))
    .map((key): FieldLine => {
      const was = value(before, key),
        now = value(after, key)
      const members = listMembers(was, now)
      return {key, before: formatValue(was), after: formatValue(now), ...(members ? {members} : {})}
    })
  return lines.filter(
    line => line.key !== 'label' || !lines.some(other => other !== line && other.before === line.before && other.after === line.after),
  )
}
