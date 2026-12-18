// Equivalence for the facts compatibility gate: whether two schemas (or any JSON values in them) are the same, each
// `$ref` followed into its target in its own revision. The gate holds what it can't compare keyword by keyword to
// this, such as a `oneOf`'s branches or a keyword it doesn't model.
import {json} from './keywords.mjs'

const isObject = value => typeof value === 'object' && value !== null && !Array.isArray(value)
const withoutReference = schema => Object.fromEntries(Object.entries(schema).filter(([key]) => key !== '$ref'))

/**
 * Whether `a` and `b` are the same where both have a `$ref`: undefined when neither can be followed (they are then
 * compared as written), else their targets, and what is beside them, are the same. `assumed` holds the pairs of
 * references being compared, assumed the same while they are, so a recursive definition ends.
 */
function sameReference(a, b, sides, assumed) {
  const before = sides.old(a.$ref)
  const after = sides.now(b.$ref)
  if (before === undefined && after === undefined) return undefined
  if (before === undefined || after === undefined) return false
  const pair = `${a.$ref} ${b.$ref}`
  if (!assumed.has(pair)) {
    assumed.add(pair)
    if (!same(before, after, sides, assumed)) return false
  }
  return same(withoutReference(a), withoutReference(b), sides, assumed)
}

function same(a, b, sides, assumed) {
  if (Array.isArray(a) && Array.isArray(b)) return a.length === b.length && a.every((value, index) => same(value, b[index], sides, assumed))
  if (!isObject(a) || !isObject(b)) return json(a) === json(b)
  if (typeof a.$ref === 'string' && typeof b.$ref === 'string') {
    const referred = sameReference(a, b, sides, assumed)
    if (referred !== undefined) return referred
  }
  const keys = new Set([...Object.keys(a), ...Object.keys(b)])
  return [...keys].every(key => Object.hasOwn(a, key) && Object.hasOwn(b, key) && same(a[key], b[key], sides, assumed))
}

/**
 * Whether `a`, in the release, and `b`, in this checkout, are the same, a reference in each resolved by `sides.old`
 * and `sides.now` (undefined for one that can't be followed, which is then compared as written).
 */
export const equivalent = (a, b, sides) => same(a, b, sides, new Set())
