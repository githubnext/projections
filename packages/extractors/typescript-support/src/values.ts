import type {Extraction} from './types.js'
import {record} from './shared.js'

/** IDs in code-unit order. */
export function compareIds(left: string, right: string): number {
  if (left < right) return -1
  return left > right ? 1 : 0
}

/** Stable domain-value identity spelling, not extraction canonicalization or hashing. */
export function stableJson(value: unknown): string {
  return JSON.stringify(value, (_, item: unknown) =>
    item !== null && typeof item === 'object' && !Array.isArray(item)
      ? Object.fromEntries(Object.entries(item).toSorted(([a], [b]) => compareIds(a, b)))
      : item,
  )
}

/** Check only the exported transport envelope; the required runner engine validates every item. */
export function exportedExtraction(value: unknown): Extraction {
  const extraction = record(value, 'Exported extraction')
  if (
    extraction.protocolVersion !== 0 ||
    typeof extraction.schema !== 'string' ||
    !Array.isArray(extraction.entities) ||
    !Array.isArray(extraction.relationships)
  ) {
    throw new Error('Exported extraction must have protocolVersion 0, schema, entities and relationships')
  }
  const items: unknown[] = [extraction.entities, extraction.relationships].flat()
  for (const entity of items) {
    const item = record(entity, 'Exported item')
    if (
      typeof item.id !== 'string' ||
      typeof item.kind !== 'string' ||
      (item.data !== undefined && (item.data === null || typeof item.data !== 'object' || Array.isArray(item.data)))
    ) {
      throw new Error('Exported item requires id, kind and optional object data')
    }
  }
  return value as Extraction
}
