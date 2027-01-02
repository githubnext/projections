// The reader for what the exact-number writer (exact-numbers.ts) wrote: a generated value the generation store replays,
// and a written extraction ("Exact numbers" and "Reserved forms" in the extractions contract).
import type {Extraction} from '@githubnext/projections-schemas'
import {exactNumber, HeldNumber, isFields, type Fields} from './exact-numbers.ts'
import type {BuiltExtraction} from './result.ts'

/** An integer's text as an exact number writes it. */
const integerText = /^-?(?:0|[1-9]\d*)$/u

/** A double's text as an exact number writes it. */
const exponentText = /^-?[1-9](?:\.\d*[1-9])?e[+-](?:0|[1-9]\d*)$/u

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

/** Each value of `fields`, decoded, never `fields` itself: an item's `data` and the `metadata` aren't forms. */
const decodedFields = (fields: unknown): unknown =>
  isFields(fields) ? Object.fromEntries(Object.entries(fields).map(([key, value]) => [key, decodedValue(value)])) : fields

/**
 * The extraction `written` holds, which `result()` or another SDK's writer wrote, as its extractor held it: in its
 * items' `data` and its `metadata`, each exact number is the number it is (an integer a `bigint`, a double a `number`),
 * and each object escaped with `~` loses one. An extractor that replays an extraction reads it with this, so that
 * `result()` writes it again as it was. Pass the extraction's JSON: of a saved document, its `extraction`; of an
 * extractor's output, all but its `warnings`. Its `correspondence`, which the runner writes and extractors don't, is
 * left out. A new extraction: `written` is unchanged.
 */
export function readWritten(written: Extraction): BuiltExtraction {
  const item = <Item extends {readonly data?: unknown}>(given: Item): Item =>
    isFields(given.data) ? {...given, data: decodedFields(given.data)} : given
  const {correspondence: _runners, ...extractors} = written
  const output: Fields = {...extractors, entities: written.entities.map(item), relationships: written.relationships.map(item)}
  if (isFields(written.metadata)) output.metadata = decodedFields(written.metadata)
  // eslint-disable-next-line @typescript-eslint/no-unsafe-type-assertion -- The same extraction as its extractor held it: an exact number is a bigint, which JSON's types leave out.
  return output as unknown as BuiltExtraction
}
