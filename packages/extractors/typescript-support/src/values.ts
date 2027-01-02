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

/** The reserved name of an exact number ("Exact numbers" in the extractions contract). */
const EXACT_NUMBER = 'exactNumber'

/** A number past JavaScript's safe integers as an exact number's text, else `undefined`, as the SDK's writer does. */
function exactText(value: number | bigint): string | undefined {
  const safe = BigInt(Number.MAX_SAFE_INTEGER)
  if (typeof value === 'bigint') return value > safe || value < -safe ? String(value) : undefined
  else if (Number.isInteger(value) && !Number.isSafeInteger(value)) return value.toExponential()
  else return undefined
}

/** A value of an item's `data` or the `metadata`, as the SDK's writer writes it. */
function writtenValue(value: unknown): unknown {
  if (typeof value === 'number' || typeof value === 'bigint') {
    const text = exactText(value)
    if (text !== undefined) return {[EXACT_NUMBER]: text}
    else return typeof value === 'bigint' ? Number(value) : value
  } else if (Array.isArray(value)) return value.map(writtenValue)
  else if (typeof value !== 'object' || value === null) return value
  const entries = Object.entries(value)
  const [only] = entries
  // An object that looks like an exact number, or an escaped one, gets one more `~`, so it reads back as itself.
  if (entries.length === 1 && only?.[0].replace(/^~*/u, '') === EXACT_NUMBER) {
    return {[`~${only[0]}`]: writtenValue(only[1])}
  } else return Object.fromEntries(entries.map(([key, item]) => [key, writtenValue(item)]))
}

/**
 * `extraction` as the SDK's writer (its `result()`) writes it, which the Rust bridge reads back
 * (`numbers::read_written`): in its items' `data` and its `metadata`, each number past JavaScript's safe integers as
 * an exact number, and each object that looks like one escaped with `~`.
 */
export function writtenExtraction(extraction: Extraction): Extraction {
  const item = <T extends {data?: unknown}>(given: T): T =>
    typeof given.data === 'object' && given.data !== null ? {...given, data: writtenValue(given.data)} : given
  const written = {
    ...extraction,
    entities: extraction.entities.map(item),
    relationships: extraction.relationships.map(item),
    ...(extraction.metadata === undefined ? {} : {metadata: writtenValue(extraction.metadata)}),
  }
  // eslint-disable-next-line @typescript-eslint/no-unsafe-type-assertion -- the same extraction, its data's values written as JSON the writer writes
  return written as Extraction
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
