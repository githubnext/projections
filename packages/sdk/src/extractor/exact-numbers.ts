// The extraction's writer for numbers past JavaScript's safe-integer range and the objects that look like the form it
// writes them in ("Exact numbers" and "Reserved forms" in the extractions contract).
import type {Entity, ExactNumber, Extraction, Relationship} from '@githubnext/projections-schemas'

/** The reserved name of an exact number. */
const exactNumber = 'exactNumber'

type Fields = Record<string, unknown>

const isFields = (value: unknown): value is Fields => typeof value === 'object' && value !== null && !Array.isArray(value)

/**
 * Whether `value` is a plain object, made by a literal, `Object.create(null)` or `JSON.parse`. Any other object (a
 * `Date`, a `URL`, a class's instance) is written as `JSON.stringify` writes it, its `toJSON()` included.
 */
function isPlain(value: unknown): value is Fields {
  if (!isFields(value)) return false
  const prototype: unknown = Object.getPrototypeOf(value)
  return prototype === Object.prototype || prototype === null
}

/** An integer's text as an exact number writes it. */
const integerText = /^-?(?:0|[1-9]\d*)$/u

/** A double's text as an exact number writes it. */
const exponentText = /^-?[1-9](?:\.\d*[1-9])?e[+-](?:0|[1-9]\d*)$/u

/**
 * A double's text an exact number held that no `number` holds (`1e+400`, or more digits than a double has), as a
 * reader gives it: it reads as the nearest `number`, and the writer writes its text back unchanged.
 */
class HeldNumber {
  readonly text: string
  constructor(text: string) {
    this.text = text
  }
  valueOf(): number {
    return Number(this.text)
  }
  toString(): string {
    return this.text
  }
  toJSON(): number {
    return Number(this.text)
  }
}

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

/** Each value of `fields`, never `fields` itself: an item's `data` and the `metadata` aren't forms. */
function writtenFields(fields: Fields): Fields {
  return Object.fromEntries(Object.entries(fields).map(([key, value]) => [key, writtenValue(value)]))
}

function writtenValue(value: unknown): unknown {
  if (value instanceof HeldNumber) return exact(value.text)
  if (typeof value === 'number' || typeof value === 'bigint') {
    const text = exactText(value)
    if (text === undefined) return typeof value === 'bigint' ? Number(value) : value
    else return exact(text)
  }
  if (Array.isArray(value)) return value.map(writtenValue)
  if (!isPlain(value)) return value
  const escaped = colliding(value)
  if (escaped === undefined) return writtenFields(value)
  else return {[`~${escaped[0]}`]: writtenValue(escaped[1])}
}

/**
 * `document` as the Engine holds it: in its items' `data` and its `metadata`, each one-key object whose key is
 * `exactNumber` after any `~` escaped with one more `~`, whatever its value, then each number past JavaScript's
 * safe-integer range (an integer-valued `number`, or a `bigint`) as an exact number, `{"exactNumber": "<text>"}`, and
 * each `bigint` within it as a `number`. A new document: `document` is unchanged.
 */
export function written(document: Extraction): Extraction {
  const item = (given: Entity | Relationship) => (isFields(given.data) ? {...given, data: writtenFields(given.data)} : given)
  const output: Fields = {...document, entities: document.entities.map(item), relationships: document.relationships.map(item)}
  if (isFields(document.metadata)) output.metadata = writtenFields(document.metadata)
  // eslint-disable-next-line @typescript-eslint/no-unsafe-type-assertion -- The same extraction with its numbers written; result() then rejects any value JSON can't hold.
  return output as unknown as Extraction
}

/**
 * The number an exact number holds, as an exact reader gives one: an integer's digits as a `bigint`, a double a
 * `number`, or a `HeldNumber` when no `number` writes its text. Undefined for any other object, one whose text isn't
 * canonical (`"n/a"`, `"007"`, `"1E+20"`) included: that is an ordinary object.
 */
function exactValue(value: Fields): bigint | number | HeldNumber | undefined {
  const entries = Object.entries(value)
  const [entry] = entries
  if (entries.length !== 1 || entry?.[0] !== exactNumber || typeof entry[1] !== 'string') return undefined
  else if (integerText.test(entry[1])) return BigInt(entry[1])
  else if (!exponentText.test(entry[1])) return undefined
  else if (Number.isFinite(Number(entry[1])) && Number(entry[1]).toExponential() === entry[1]) return Number(entry[1])
  else return new HeldNumber(entry[1])
}

function decodedValue(value: unknown): unknown {
  if (Array.isArray(value)) return value.map(decodedValue)
  if (!isFields(value)) return value
  const number = exactValue(value)
  if (number !== undefined) return number
  const entries = Object.entries(value)
  const only = entries.length === 1
  return Object.fromEntries(
    entries.map(([key, item]) => [
      only && key.startsWith('~') && key.replace(/^~*/u, '') === exactNumber ? key.slice(1) : key,
      decodedValue(item),
    ]),
  )
}

/**
 * `value` as an extractor holds it, read back from what a writer wrote (a generated value the generation store
 * replays): each exact number as the number it is, an integer as a `bigint` and a double as a `number`, and each
 * escaped key with one `~` less. `result()` writes it back as it was.
 */
export function decoded<Value>(value: Value): Value {
  // eslint-disable-next-line @typescript-eslint/no-unsafe-type-assertion -- The same value as an extractor holds it: an exact number is a bigint, which JSON's types leave out.
  return decodedValue(value) as Value
}
