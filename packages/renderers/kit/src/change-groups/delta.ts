// A change's delta (see `identicalChangeGroups`): what it changed, as one string two identical changes share.
import type {Entity, Relationship} from '@githubnext/projections-schemas'
import type {EntityChange} from '@githubnext/projections-renderer-sdk/presentation'

/** Fields that say where an item came from or what it was called before, not what it is: no part of a change's delta. */
const provenance: ReadonlySet<string> = new Set(['id', 'from', 'to', 'evidence', 'previousIds'])

/** Orders strings by their UTF-16 code units, as the engine does, so groups never depend on a locale. */
export const byCodeUnits = (a: string, b: string) => (a < b ? -1 : Number(a > b))

/** Extracted JSON as one string, its objects' keys sorted, so two equal values always read the same. */
function canonical(value: unknown): string {
  if (Array.isArray(value)) return `[${value.map(canonical).join(',')}]`
  if (value !== null && typeof value === 'object') {
    const entries = Object.entries(value)
      .filter(([, item]) => item !== undefined)
      .toSorted(([a], [b]) => byCodeUnits(a, b))
    return `{${entries.map(([key, item]) => `${JSON.stringify(key)}:${canonical(item)}`).join(',')}}`
  }
  return JSON.stringify(value)
}

/** An item's fields as its change reads them, each as one string: its own fields, and each `data` field by name. */
function fieldsOf(item: Entity | Relationship): Map<string, string> {
  const fields = new Map<string, string>()
  for (const [key, value] of Object.entries(item)) {
    if (provenance.has(key) || value === undefined) continue
    if (key === 'data' && value !== null && typeof value === 'object' && !Array.isArray(value)) {
      for (const [name, field] of Object.entries(value)) if (field !== undefined) fields.set(`data.${name}`, canonical(field))
    } else {
      fields.set(key, canonical(value))
    }
  }
  return fields
}

/**
 * A change's delta, as one string: for an item both revisions have, each field that differs, with its value before
 * and after (absent as the empty string, which no JSON value is); for one only one revision has, everything it holds.
 */
export function delta(row: EntityChange<Entity> | EntityChange<Relationship>): string {
  const was = row.before && fieldsOf(row.before)
  const now = row.after && fieldsOf(row.after)
  if (!was || !now) return canonical([...(was ?? now ?? new Map<string, string>())].toSorted(([a], [b]) => byCodeUnits(a, b)))
  const keys = [...new Set([...was.keys(), ...now.keys()])].toSorted(byCodeUnits)
  return canonical(keys.filter(key => was.get(key) !== now.get(key)).map(key => [key, was.get(key) ?? '', now.get(key) ?? '']))
}

/**
 * The fields a change changed, by name (`label`, `data.ms`): for an item both revisions have, those that differ; for
 * one only one revision has, everything it holds.
 */
export function changedKeys(row: EntityChange<Entity> | EntityChange<Relationship>): string[] {
  const was = row.before && fieldsOf(row.before)
  const now = row.after && fieldsOf(row.after)
  if (!was || !now) return [...(was ?? now ?? new Map<string, string>()).keys()]
  return [...new Set([...was.keys(), ...now.keys()])].filter(key => was.get(key) !== now.get(key))
}
