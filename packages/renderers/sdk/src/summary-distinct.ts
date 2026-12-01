import type {Entity, Extraction, Relationship} from '@githubnext/projections-schemas'
import type {SummaryNoun} from './protocol.js'
import type {SummaryCount, SummarySubject} from './summary.js'

/**
 * A kind counted by a key rather than item by item (see `SummaryNouns`): items that share a key count once, so a
 * tool's several schemas, say, are one tool. Its words are `noun`, or the host's.
 */
export interface SummaryKindCount {
  /** The kind's words; the host's words (`humanizeKind`) when absent. */
  noun?: SummaryNoun
  /** The key an item of the kind counts by; `undefined` leaves the item out of the count. */
  distinct: (item: Entity | Relationship) => string | undefined
}

/** Whether a `SummaryNouns` entry counts its kind by key. */
export function isKindCount(entry: SummaryNoun | SummaryKindCount | false | undefined): entry is SummaryKindCount {
  return typeof entry === 'object' && 'distinct' in entry && typeof entry.distinct === 'function'
}

/**
 * A kind's counts by key: the distinct keys of its items in the extraction (in `after` for a comparison) and, for a
 * comparison, the keys only `after` has (`added`), the keys only `before` has (`removed`) and the keys both have whose
 * items the comparison changed (`modified`).
 */
export function distinctCounts(subject: SummarySubject, count: SummaryCount, distinct: SummaryKindCount['distinct']): SummaryCount {
  const keys = (extraction: Extraction) => {
    const found = new Map<string, string>()
    for (const item of extraction[count.collection] as (Entity | Relationship)[]) {
      if (item.kind !== count.kind) continue
      const key = distinct(item)
      if (key !== undefined) found.set(item.id, key)
    }
    return found
  }
  if (subject.mode === 'extraction') {
    return {collection: count.collection, kind: count.kind, count: new Set(keys(subject.extraction).values()).size}
  }
  const before = keys(subject.before)
  const after = keys(subject.after)
  const was = new Set(before.values())
  const now = new Set(after.values())
  const changed = new Set<string>()
  for (const change of subject.comparison.changes) {
    if (change.status === 'unchanged' || change.collection !== count.collection) continue
    for (const id of change.before) {
      const key = before.get(id)
      if (key !== undefined && now.has(key)) changed.add(key)
    }
    for (const id of change.after) {
      const key = after.get(id)
      if (key !== undefined && was.has(key)) changed.add(key)
    }
  }
  const added = [...now].filter(key => !was.has(key)).length
  const removed = [...was].filter(key => !now.has(key)).length
  return {
    collection: count.collection,
    kind: count.kind,
    count: now.size,
    ...(added ? {added} : {}),
    ...(removed ? {removed} : {}),
    ...(changed.size ? {modified: changed.size} : {}),
  }
}
