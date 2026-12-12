// A renderer's declared nouns (`DeclaredNouns`), as its manifest carries them.
import {declaredNounKeyPattern, record, keys} from './validation.js'
import type {DeclaredNoun, DeclaredNouns} from './summary/figure.js'
import {protocolLimits, rendererLimits} from '../constants.js'

/**
 * Validated declared nouns (see `DeclaredNouns`), or undefined: at most `protocolLimits.nouns` keys, each a kind or a
 * collection and a kind, and each value `false` or a summary noun with an optional `summary: false`.
 */
export function parseDeclaredNouns(value: unknown): DeclaredNouns | undefined {
  if (!record(value)) return undefined
  const entries = Object.entries(value)
  if (entries.length > protocolLimits.nouns) return undefined
  const result: [string, DeclaredNoun | false][] = []
  for (const [key, entry] of entries) {
    const declared = declaredNoun(entry)
    if (!declaredNounKeyPattern.test(key) || declared === undefined) return undefined
    result.push([key, declared])
  }
  // Built from entries, so a key such as `__proto__` stays an own entry rather than setting the prototype.
  return Object.fromEntries(result)
}

/** One validated entry: `false`, or a summary noun with an optional `summary: false`. */
function declaredNoun(entry: unknown): DeclaredNoun | false | undefined {
  if (entry === false) return false
  if (!record(entry) || !keys(entry, ['singular', 'plural', 'summary'])) return undefined
  if (entry.summary !== undefined && entry.summary !== false) return undefined
  if (!nounWord(entry.singular) || !nounWord(entry.plural)) return undefined
  const noun = {singular: entry.singular, plural: entry.plural}
  return entry.summary === false ? {...noun, summary: false} : noun
}

/**
 * A declared noun's word: not blank, and at most `rendererLimits.summaryNoun` characters counted as code points, as the
 * manifest schema's `maxLength` counts them.
 */
function nounWord(value: unknown): value is string {
  // eslint-disable-next-line @typescript-eslint/no-misused-spread -- Spreading a string yields its code points, which this counts.
  return typeof value === 'string' && value.trim().length > 0 && [...value].length <= rendererLimits.summaryNoun
}
