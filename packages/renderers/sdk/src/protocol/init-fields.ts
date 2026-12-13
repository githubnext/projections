// Validating the optional fields of a host's `init`: the definition's kinds, the opening focus and the review.
import {kindColors, type ComparisonReview, type KindColor} from '@githubnext/projections-schemas'
import {rendererLimits, type RendererKind} from './frame.js'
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
    if (typeof color === 'string' && (kindColors as readonly string[]).includes(color)) parsed.color = color as KindColor
    if (record(noun) && label(noun.singular, rendererLimits.summaryNoun) && label(noun.plural, rendererLimits.summaryNoun)) {
      parsed.noun = {singular: noun.singular, plural: noun.plural}
    }
    if (parsed.color || parsed.noun) kinds[kind] = parsed
  }
  return Object.keys(kinds).length ? kinds : undefined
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
