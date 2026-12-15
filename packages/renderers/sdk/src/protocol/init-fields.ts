// Validating the optional fields of a host's `init`: the definition's kinds, the opening focus and the review.
import {kindColors, type ComparisonReview, type KindColor} from '@githubnext/projections-schemas'
import {rendererLimits, type RendererField, type RendererKind} from './frame.js'
import {label, record} from './validation.js'
import {protocolLimits} from '../constants.js'

/** A definition's kind presentation, keeping only well-formed entries (see `RendererProjection.kinds`). */
export function parseKinds(value: unknown): Record<string, RendererKind> | undefined {
  if (!record(value)) return undefined
  const kinds: Record<string, RendererKind> = {}
  for (const [kind, entry] of Object.entries(value).slice(0, protocolLimits.kinds)) {
    if (!kind || kind.length > rendererLimits.summaryKind || !record(entry)) continue
    const {color, noun} = entry
    const parsed: RendererKind = {}
    if (typeof entry.icon === 'string' && entry.icon.length <= protocolLimits.kindField && /^[a-z0-9-]+$/u.test(entry.icon)) {
      parsed.icon = entry.icon
    }
    if (typeof color === 'string' && (kindColors as readonly string[]).includes(color)) parsed.color = color as KindColor
    if (record(noun) && label(noun.singular, rendererLimits.summaryNoun) && label(noun.plural, rendererLimits.summaryNoun)) {
      parsed.noun = {singular: noun.singular, plural: noun.plural}
    }
    const fields = parseFields(entry.fields)
    if (fields) parsed.fields = fields
    if (parsed.color || parsed.icon || parsed.noun || parsed.fields) kinds[kind] = parsed
  }
  return Object.keys(kinds).length ? kinds : undefined
}

/** A kind's field presentation, keeping only fields with a well-formed phrase (see `RendererKind.fields`). */
function parseFields(value: unknown): Record<string, RendererField> | undefined {
  if (!record(value)) return undefined
  const fields: [string, RendererField][] = []
  for (const [field, entry] of Object.entries(value).slice(0, protocolLimits.kindFields)) {
    if (!field || Array.from(field).length > protocolLimits.kindField || !record(entry)) continue
    const {phrase} = entry
    // As the definition schema counts it: code points, not UTF-16 units.
    if (typeof phrase === 'string' && phrase.trim().length > 0 && Array.from(phrase).length <= protocolLimits.fieldPhrase) {
      fields.push([field, {phrase}])
    }
  }
  // Own entries whatever their names, `__proto__` included, which an assignment would take as the prototype.
  return fields.length ? Object.fromEntries(fields) : undefined
}

/**
 * One of a noun's words as the definition schema and the CLI accept it: text that isn't blank, at most `summaryNoun`
 * characters (code points, not UTF-16 units).
 */
function nounWords(value: unknown): value is string {
  return typeof value === 'string' && value.trim().length > 0 && Array.from(value).length <= rendererLimits.summaryNoun
}

/** A definition's projection noun (`RendererProjection.noun`), or undefined when it is missing or malformed. */
export function parseNoun(value: unknown): {singular: string; plural: string} | undefined {
  if (!record(value)) return undefined
  const {singular, plural} = value
  return nounWords(singular) && nounWords(plural) ? {singular, plural} : undefined
}

/** A valid `RendererFocus`, or undefined when the init has none. */
export function focus(value: unknown): boolean {
  if (value === undefined) return true
  if (!record(value)) return false
  const {on, id, fit, ...rest} = value
  return (
    !Object.keys(rest).length &&
    (on === undefined || on === 'changes' || on === 'all') &&
    (id === undefined || (typeof id === 'string' && id.length <= rendererLimits.textLength)) &&
    (fit === undefined || typeof fit === 'boolean')
  )
}

const count = (value: unknown): value is number => typeof value === 'number' && Number.isSafeInteger(value) && value >= 0

/**
 * Whether a value is a comparison's review as the engine makes it (`ComparisonReview`, a comparison `init`'s
 * `review`): its four counts, and a `status` that agrees with them (`changed` exactly when a change is reviewable).
 */
export function isComparisonReview(value: unknown): value is ComparisonReview {
  if (!record(value)) return false
  const {status, reviewable, content, identity, variation} = value
  return count(reviewable) && count(content) && count(identity) && count(variation) && status === (reviewable > 0 ? 'changed' : 'unchanged')
}
