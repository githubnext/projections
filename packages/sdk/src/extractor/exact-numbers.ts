// The extraction's writer for numbers past JavaScript's safe-integer range and the objects that look like the form it
// writes them in ("Exact numbers" and "Reserved forms" in the extractions contract).
import {reservedFormsField, type Entity, type ExactNumber, type Extraction, type Relationship} from '@githubnext/projections-schemas'

/** The reserved name of an exact number. */
const exactNumber = 'exactNumber'

type Fields = Record<string, unknown>

const isFields = (value: unknown): value is Fields => typeof value === 'object' && value !== null && !Array.isArray(value)

/** An exact number of `text`. */
const exact = (text: string): ExactNumber => ({[exactNumber]: text})

/**
 * The canonical text of a number the Engine can't hold, undefined for one it can: a `bigint` outside ±(2^53 − 1) as
 * its digits, and an integer-valued `number` of that magnitude, a double, in exponent form as `toExponential()` writes
 * it (`1e+308`, `9.223372036854776e+18`), so it never shares a text with an integer.
 */
function exactText(value: number | bigint): string | undefined {
  const safe = BigInt(Number.MAX_SAFE_INTEGER)
  if (typeof value === 'bigint') {
    if (value > safe || value < -safe) return String(value)
    return undefined
  } else if (Number.isInteger(value) && !Number.isSafeInteger(value)) {
    return value.toExponential()
  } else {
    return undefined
  }
}

/** A one-key object's key and value, when its key is `exactNumber` after zero or more `~`. */
function colliding(value: Fields): [string, unknown] | undefined {
  const entries = Object.entries(value)
  const [entry] = entries
  if (entries.length === 1 && entry?.[0].replace(/^~*/u, '') === exactNumber) return entry
  else return undefined
}

/** How one extraction is written: whether it escapes (one already written doesn't), and whether it escaped or wrote any. */
class Writer {
  declared = false
  readonly escaping: boolean
  constructor(escaping: boolean) {
    this.escaping = escaping
  }

  /** Each value of `fields`, never `fields` itself: an item's `data` and the `metadata` aren't forms. */
  fields(fields: Fields): Fields {
    return Object.fromEntries(Object.entries(fields).map(([key, value]) => [key, this.value(value)]))
  }

  value(value: unknown): unknown {
    if (typeof value === 'number' || typeof value === 'bigint') {
      const text = exactText(value)
      if (text === undefined) return typeof value === 'bigint' ? Number(value) : value
      this.declared = true
      return exact(text)
    }
    if (Array.isArray(value)) return value.map(item => this.value(item))
    if (!isFields(value)) return value
    const escaped = this.escaping ? colliding(value) : undefined
    if (escaped === undefined) return this.fields(value)
    this.declared = true
    return {[`~${escaped[0]}`]: this.value(escaped[1])}
  }
}

/**
 * `document` as the Engine holds it: in its items' `data` and its `metadata`, each one-key object whose key is
 * `exactNumber` after any `~` escaped with one more `~`, whatever its value, then each number past JavaScript's
 * safe-integer range (an integer-valued `number`, or a `bigint`) as an exact number, `{"exactNumber": "<text>"}`, and
 * each `bigint` within it as a `number`. It declares `exactNumber` in its `reservedForms` when it escaped or wrote any;
 * one that declares it already is escaped already, so only its numbers are written. A new document: `document` is
 * unchanged.
 */
export function written(document: Extraction): Extraction {
  const names: string[] = [...(document[reservedFormsField] ?? [])]
  const writer = new Writer(!names.includes(exactNumber))
  const item = (given: Entity | Relationship) => (isFields(given.data) ? {...given, data: writer.fields(given.data)} : given)
  const output: Fields = {...document, entities: document.entities.map(item), relationships: document.relationships.map(item)}
  if (isFields(document.metadata)) output.metadata = writer.fields(document.metadata)
  if (writer.declared && writer.escaping) output[reservedFormsField] = [...names, exactNumber]
  // eslint-disable-next-line @typescript-eslint/no-unsafe-type-assertion -- The same extraction with its numbers written; result() then rejects any value JSON can't hold.
  return output as unknown as Extraction
}
