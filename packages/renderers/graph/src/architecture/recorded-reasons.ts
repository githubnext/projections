import type {EntityChange} from '@githubnext/projections-renderer-sdk/presentation'
import type {Comparison, Entity} from '@githubnext/projections-schemas'

function record(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value)
}

function verdict(value: unknown) {
  const items: readonly unknown[] = Array.isArray(value) ? value : [value]
  for (const item of items) {
    const text = record(item) ? (item.verdict ?? item.name) : item
    if (typeof text === 'string' && text.trim()) return text.trim()
  }
  return undefined
}

/** Annotations are local to a rules comparator unless it publishes them in metadata. */
export function recordedReasons(comparison: Comparison | undefined) {
  const reasons = new Map<string, string>()
  const split = new Map<string, string>()
  const merged = new Map<string, string>()
  const metadata: Record<string, unknown> = comparison?.metadata ?? {}
  const tables = [metadata, ...Object.values(metadata).filter(record)].flatMap(namespace =>
    [namespace.interpretations, namespace.annotations].filter(record),
  )
  for (const change of comparison?.changes ?? []) {
    if (change.collection !== 'entities' || change.status === 'unchanged') continue
    let text = change.summary?.trim()
    for (const table of tables) {
      if (!Object.hasOwn(table, change.id)) continue
      const annotation = verdict(table[change.id])
      if (annotation) {
        text = annotation
        break
      }
    }
    if (!text) continue
    reasons.set(change.id, text)
    if (change.correspondence === 'split') for (const id of change.after.slice(1)) split.set(id, text)
    if (change.correspondence === 'merge') for (const id of change.before.slice(1)) merged.set(id, text)
  }
  // Further parts have synthetic row IDs. Their original item IDs are unique only within a revision.
  return (row: EntityChange<Entity>) => {
    if (row.correspondence === 'split' && row.after && !row.before) return split.get(row.after.id)
    if (row.correspondence === 'merge' && row.before && !row.after) return merged.get(row.before.id)
    return reasons.get(row.id)
  }
}
