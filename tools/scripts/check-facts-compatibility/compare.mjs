// The facts compatibility gate's comparator: whether a fact kind's schema now still accepts every fact its schema at
// the last release did (docs/contracts/facts.md#the-compatibility-gate). It is conservative: it passes only what it can
// prove additive keyword by keyword, and reports anything else, so a maintainer reads a doubtful change rather than a
// breaking one slipping through.
//
// Every keyword is a constraint of its own: those keywords.mjs models are compared one by one, a `$ref` site's other
// keywords as a schema of their own and its target as another, `anyOf` branches by position, and a `oneOf` (whose
// exclusivity a changed branch can break) and every keyword it doesn't model only when unchanged (equivalent.mjs).
import {equivalent} from './equivalent.mjs'
import {keywordProblems, problem, valueKeywords} from './keywords.mjs'
import {resolver, rooted} from './references.mjs'

/** The keywords the walk below follows. */
const structureKeywords = ['$ref', '$defs', 'properties', 'additionalProperties', 'items', 'anyOf', 'oneOf']
/** Keywords that validate nothing. */
const annotations = [
  '$schema',
  '$id',
  '$comment',
  'title',
  'description',
  'examples',
  'default',
  'deprecated',
  'readOnly',
  'writeOnly',
  'stability',
]
const modeled = new Set([...valueKeywords, ...structureKeywords, ...annotations])

const segment = name => String(name).replaceAll('~', '~0').replaceAll('/', '~1')
/** A location under `at`, on each side: `{old, now}`, each a URL whose fragment is a JSON pointer. */
const child = (at, ...names) => ({old: [at.old, ...names.map(segment)].join('/'), now: [at.now, ...names.map(segment)].join('/')})
const isSchema = value => typeof value === 'object' && value !== null

/** The schema an absent or `true` schema is: one that accepts anything. */
const accepting = schema => (schema === undefined || schema === true ? {} : schema)

/** Each keyword the gate doesn't model (`allOf`, `not`, `format`, …) that differs at all. */
function unmodeledProblems(before, after, at, context) {
  const keys = [...new Set([...Object.keys(before), ...Object.keys(after)])].filter(key => !modeled.has(key))
  return keys
    .filter(key => !equivalent(before[key], after[key], context))
    .map(key => problem(at.now, `${key} changed, and the gate doesn't compare it, so it can't prove the change additive`))
}

/**
 * The schemas a reference, or a definition, names on each side, compared once per pair of locations (recorded before
 * descending, so a recursive definition ends); a later pair already compared adds nothing.
 */
function targetProblems(before, after, at, context) {
  const pair = `${at.old} ${at.now}`
  if (context.seen.has(pair)) return []
  context.seen.add(pair)
  return compareSchemas(before, after, at, context)
}

/**
 * A `$ref` added, or one whose targets differ. Removing one only loosens: what is beside it is compared on its own. A
 * reference neither side can follow (published elsewhere) passes only when unchanged.
 */
function referenceProblems(before, after, at, context) {
  if (after.$ref === undefined) return []
  if (before.$ref === undefined) return [problem(at.now, `$ref added: ${after.$ref}`)]
  const old = context.old(before.$ref)
  const now = context.now(after.$ref)
  if (old === undefined && now === undefined) {
    return before.$ref === after.$ref
      ? []
      : [problem(at.now, `$ref changed from ${before.$ref} to ${after.$ref}, which the gate can't follow`)]
  }
  if (old === undefined) return [problem(at.now, `$ref ${before.$ref} can't be followed in the release`)]
  if (now === undefined) return [problem(at.now, `$ref ${after.$ref} can't be followed`)]
  const found = targetProblems(old, now, {old: before.$ref, now: after.$ref}, context)
  if (before.$ref === after.$ref || !found.length) return found
  return [problem(at.now, `$ref changed from ${before.$ref} to ${after.$ref}, which may reject what the old target accepted`), ...found]
}

/**
 * Each property removed or narrowed. A new one is additive (rule 1, a new optional field), unless the release
 * constrained undeclared properties with an `additionalProperties` schema, which it is then compared with.
 */
function propertyProblems(before, after, at, context) {
  const old = before.properties ?? {}
  const now = after.properties ?? {}
  const names = [...new Set([...Object.keys(old), ...Object.keys(now)])]
  return names.flatMap(name => {
    const where = child(at, 'properties', name)
    if (!Object.hasOwn(now, name)) return [problem(where.now, 'property removed')]
    if (Object.hasOwn(old, name)) return compareSchemas(old[name], now[name], where, context)
    return isSchema(before.additionalProperties) ? compareSchemas(before.additionalProperties, now[name], where, context) : []
  })
}

function nestedProblems(before, after, at, context) {
  const additional = before.additionalProperties !== undefined || after.additionalProperties !== undefined
  const items = before.items !== undefined || after.items !== undefined
  const definitions = Object.entries(before.$defs ?? {}).flatMap(([name, schema]) => {
    const where = child(at, '$defs', name)
    if (!Object.hasOwn(after.$defs ?? {}, name)) return [problem(where.now, 'definition removed')]
    return targetProblems(schema, after.$defs[name], where, context)
  })
  return [
    ...(additional
      ? compareSchemas(before.additionalProperties, after.additionalProperties, child(at, 'additionalProperties'), context)
      : []),
    ...(items ? compareSchemas(before.items, after.items, child(at, 'items'), context) : []),
    ...definitions,
  ]
}

/**
 * `anyOf` branches by position: one removed fails, one changed is compared, one added at the end passes. A `oneOf`
 * rejects a value two branches accept, so any change to its branches may reject a fact: it passes only unchanged.
 * A combinator removed only loosens, and one added (or turned into the other) fails.
 */
function branchProblems(before, after, at, context) {
  const problems = []
  if (after.anyOf !== undefined && before.anyOf === undefined) problems.push(problem(at.now, 'anyOf added'))
  if (Array.isArray(after.anyOf) && Array.isArray(before.anyOf)) {
    before.anyOf.forEach((branch, index) => {
      const where = child(at, 'anyOf', index)
      if (index >= after.anyOf.length) problems.push(problem(where.now, 'anyOf branch removed'))
      else problems.push(...compareSchemas(branch, after.anyOf[index], where, context))
    })
  }
  if (after.oneOf !== undefined && !equivalent(before.oneOf, after.oneOf, context)) {
    const message = before.oneOf === undefined ? 'oneOf added' : "oneOf branches changed: exclusivity can't be proven"
    problems.push(problem(at.now, message))
  }
  return problems
}

/** How a comparison resolves references on each side (`loadBefore` and `loadAfter` load published schemas by URL). */
export function comparison(before, after, {loadBefore, loadAfter} = {}) {
  return {old: resolver(before, loadBefore), now: resolver(after, loadAfter), seen: new Set()}
}

/**
 * What the schema `after` may reject that `before` accepted, each `{at, message}` with the location (a URL whose
 * fragment is a JSON pointer) of the schema it is in. `at` locates the two schemas, and `context` (`comparison`)
 * resolves their references. Loosening and additions the comparator can prove pass; anything else is reported.
 */
export function compareSchemas(before, after, at = {old: '#', now: '#'}, context = comparison(before, after)) {
  if (before === false) return []
  if (after === false) return [problem(at.now, 'now rejects every value')]
  const old = accepting(before)
  const now = accepting(after)
  return [
    ...unmodeledProblems(old, now, at, context),
    ...keywordProblems(old, now, at.now),
    ...referenceProblems(old, now, at, context),
    ...propertyProblems(old, now, at, context),
    ...nestedProblems(old, now, at, context),
    ...branchProblems(old, now, at, context),
  ]
}

/** Whether a kind's schema makes no promise: `"stability": "experimental"` at its root. */
export const isExperimental = schema => schema?.stability === 'experimental'
/** Whether a kind's schema marks it deprecated, `"deprecated": true` at its root, so it may be dropped. */
export const isDeprecated = schema => schema?.deprecated === true

/**
 * The problems with one kind, given its schema at the last release (`released`) and now (`current`), either undefined
 * where the kind doesn't exist, and loaders for the published schemas their references name in each (`comparison`),
 * each once, located relative to the kind's own schema. A kind that didn't exist or was experimental in the release
 * imposes nothing; a stable one may be dropped or made experimental only once deprecated, and otherwise changes only
 * additively.
 */
export function compareKind(released, current, loaders = {}) {
  if (!released || isExperimental(released)) return []
  if (!current) return isDeprecated(released) ? [] : [problem('#', 'stable kind removed without a deprecation')]
  if (isExperimental(current) && !isDeprecated(released) && !isDeprecated(current)) {
    return [problem('#', 'stable kind turned experimental without a deprecation')]
  }
  const before = rooted(released)
  const after = rooted(current)
  const own = after.$id ?? ''
  const found = targetProblems(before, after, {old: `${before.$id ?? ''}#`, now: `${own}#`}, comparison(before, after, loaders))
  const lines = new Map(
    found.map(({at, message}) => [`${at} ${message}`, {at: own && at.startsWith(`${own}#`) ? at.slice(own.length) : at, message}]),
  )
  return [...lines.values()]
}
