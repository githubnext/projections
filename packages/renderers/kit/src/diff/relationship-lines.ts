// A relationship's changes as text lines, as `fieldLines` gives an entity's.
import type {Relationship} from '@githubnext/projections-schemas'
import {sameValue} from './fields.js'
import {formatChange, listMembers, type FieldLine} from './lines.js'

/**
 * A relationship's changes between two versions as text lines, as `fieldLines` gives an entity's: its label, its kind,
 * then each `data` field by name (`data.kind` for one named like either of those; or only `fields`, in that order), values verbatim (`formatChange`: as JSON where two would read alike), and a list of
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
  // Its own label and kind, then its data fields, a data field named like one of them told apart (`data.kind`).
  const own = (name: string) => (relationship: Relationship) =>
    name === 'label' ? relationship.label : name === 'kind' ? relationship.kind : relationship.data?.[name]
  const data = (name: string) => (relationship: Relationship) => relationship.data?.[name]
  const named = (name: string) => name === 'label' || name === 'kind'
  const dataKeys = [...new Set([...Object.keys(before.data ?? {}), ...Object.keys(after.data ?? {})])].toSorted()
  const fields = options.fields
    ? options.fields.map(name => ({key: name, read: own(name)}))
    : [
        {key: 'label', read: own('label')},
        {key: 'kind', read: own('kind')},
        ...dataKeys.map(name => ({key: named(name) ? `data.${name}` : name, read: data(name)})),
      ]
  const lines = fields
    .filter(field => !exclude.has(field.key) && !sameValue(field.read(before), field.read(after)))
    .map((field): FieldLine => {
      const was = field.read(before),
        now = field.read(after)
      const members = listMembers(was, now)
      return {key: field.key, ...formatChange(was, now), ...(members ? {members} : {})}
    })
  return lines.filter(
    line => line.key !== 'label' || !lines.some(other => other !== line && other.before === line.before && other.after === line.after),
  )
}
