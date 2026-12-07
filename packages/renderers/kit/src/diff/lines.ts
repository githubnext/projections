import type {Entity} from '@githubnext/projections-schemas'
import type {EntityChange} from '@githubnext/projections-renderer-sdk/presentation'
import {fieldChanges, sameValue} from './fields.js'

/** One field change as text, for drawing inline (see `ValueChange` and GraphCanvas `changedFields`). */
export interface FieldLine {
  /** The field's name, or a leaf's path within an object field (`hardwareProfile.vmSize`, `ingress[0].from_port`). */
  key: string
  /** The Before value as written (`formatValue`): `null` when absent. */
  before: string
  /** The After value as written (`formatValue`): `null` when absent. */
  after: string
  /**
   * The line only says something changed, in words (`key`, such as `2 other fields changed`), without values: for
   * changes too bulky for a card, which the host's details show.
   */
  summary?: true
  /** `key` is in plain words (`test tokens`), drawn as human text rather than as the field's identifier. */
  prose?: true
  /**
   * A list's change as the members it gained and lost (see `listMembers`), each as written: drawn as those members
   * rather than the two lists whole, where one changed item hides among the rest.
   */
  members?: ListMembers
  /**
   * The items whose change the line shows, when they aren't the card it is drawn on: a relationship into the card (see
   * `GraphCanvasProps.changedRelationshipFields`). Its values are marked as theirs (the SDK's `changedValueOf`).
   */
  of?: readonly string[]
}

/** The members a list gained and lost (see `listMembers`), each as written (`formatValue`), in list order. */
export interface ListMembers {
  /** Members the After list has more of than the Before one. */
  added: readonly string[]
  /** Members the Before list has more of than the After one. */
  removed: readonly string[]
}

type Scalar = string | number | boolean | null
const isScalar = (value: unknown): value is Scalar =>
  value === null || typeof value === 'string' || typeof value === 'number' || typeof value === 'boolean'

/**
 * What a list of strings, numbers or booleans gained and lost between two revisions, counting repeats: `['a', 'b']`
 * to `['a', 'c', 'b']` added `c`. Undefined unless both are such lists, when the members both keep changed order (or
 * only the order changed), and when a member gained reads the same as one lost.
 */
export function listMembers(before: unknown, after: unknown): ListMembers | undefined {
  if (!Array.isArray(before) || !Array.isArray(after) || !before.every(isScalar) || !after.every(isScalar)) return undefined
  const key = (value: Scalar) => JSON.stringify(value)
  // Each list's members the other has as many of (`kept`), in order, and the rest (`extra`).
  const split = (from: readonly Scalar[], other: readonly Scalar[]) => {
    const left = new Map<string, number>()
    for (const value of other) left.set(key(value), (left.get(key(value)) ?? 0) + 1)
    const kept: string[] = [],
      extra: string[] = []
    for (const value of from) {
      const count = left.get(key(value)) ?? 0
      if (count) {
        left.set(key(value), count - 1)
        kept.push(key(value))
      } else extra.push(formatValue(value))
    }
    return {kept, extra}
  }
  const was = split(before, after),
    now = split(after, before)
  // Members both keep in another order: the order changed too, which members alone wouldn't say.
  if (was.kept.join('\u0000') !== now.kept.join('\u0000')) return undefined
  // Members that read alike (`"1"` and `1`) would hide the change: the lists show whole instead.
  const lost = new Set(was.extra)
  if (now.extra.some(member => lost.has(member))) return undefined
  return now.extra.length || was.extra.length ? {added: now.extra, removed: was.extra} : undefined
}

/**
 * A change's two values as `formatValue` writes them, as JSON both when that would write different values alike
 * (`false` and `"false"`, `1` and `"1"`), so the line still shows the change.
 */
export function formatChange(before: unknown, after: unknown): {before: string; after: string} {
  const [was, now] = [formatValue(before), formatValue(after)]
  if (was !== now) return {before: was, after: now}
  const json = (value: unknown, written: string) => (value === undefined ? written : JSON.stringify(value))
  return {before: json(before, was), after: json(after, now)}
}

/** An extracted value as it is written: strings as they are, everything else as JSON, and an absent value as `null`. */
export function formatValue(value: unknown): string {
  if (value === undefined || value === null) return 'null'
  return typeof value === 'string' ? value : JSON.stringify(value)
}

const isRecord = (value: unknown): value is Record<string, unknown> => typeof value === 'object' && value !== null && !Array.isArray(value)

/**
 * What differs between two values, down to the leaves: objects by key
 * (`hardwareProfile.vmSize`) and arrays of the same length by index
 * (`ingress[0].from_port`), in key order; anything else, or arrays whose
 * length changed, whole.
 */
export function leafChanges(a: unknown, b: unknown, path: string): {key: string; before: unknown; after: unknown}[] {
  if (sameValue(a, b)) return []
  if (isRecord(a) && isRecord(b)) {
    return [...new Set([...Object.keys(a), ...Object.keys(b)])]
      .toSorted()
      .flatMap(key => leafChanges(a[key], b[key], path ? `${path}.${key}` : key))
  }
  if (Array.isArray(a) && Array.isArray(b) && a.length === b.length && path) {
    return a.flatMap((value, index) => leafChanges(value, b[index], `${path}[${index}]`))
  }
  return [{key: path, before: a, after: b}]
}

/**
 * Field changes between two versions as text lines (see `fieldChanges`),
 * `data` fields only unless `fields` names others; values verbatim
 * (`formatValue`), and a list of strings, numbers or booleans with the
 * members it gained and lost (`listMembers`). Pass `object` to compare the fields of one object-valued
 * `data` field instead, such as a resource's `values`, down to the leaves
 * that changed (see `leafChanges`), so a nested setting reads as its own path
 * (`properties.hardwareProfile.vmSize`) rather than the whole object twice.
 */
export function fieldLines(
  row: EntityChange<Entity>,
  options: {fields?: readonly string[]; exclude?: readonly string[]; object?: string} = {},
): FieldLine[] {
  const {before, after} = row
  if (!before || !after) return []
  const exclude = new Set(options.exclude ?? [])
  if (options.object) {
    const of = (entity: Entity) => {
      const value = entity.data?.[options.object!]
      return typeof value === 'object' && value !== null && !Array.isArray(value) ? (value as Record<string, unknown>) : {}
    }
    return leafChanges(of(before), of(after), '')
      .filter(change => !exclude.has(change.key.split(/[.[]/u)[0]!))
      .map(change => ({key: change.key, ...formatChange(change.before, change.after)}))
  }
  // Only `data` fields unless `fields` names the entity's own: a `data.label` stays a field, never the entity's label.
  const compared = options.fields
    ? {fields: options.fields}
    : {data: [...new Set([...Object.keys(before.data ?? {}), ...Object.keys(after.data ?? {})])].toSorted()}
  return fieldChanges(before, after, compared)
    .filter(change => !exclude.has(change.key))
    .map(change => {
      const members = listMembers(change.before, change.after)
      return {key: change.key, ...formatChange(change.before, change.after), ...(members ? {members} : {})}
    })
}
