// The facts compatibility gate's keyword rules: what one schema's own value keywords (type, values, bounds, pattern,
// required) reject that the release's accepted. compare.mjs walks the structure and calls these at each schema, and
// lists the keywords neither models, whose every difference is a problem.

export const problem = (at, message) => ({at, message})
export const json = value => JSON.stringify(value)

/** Keywords that may only fall: adding or raising one rejects facts the release accepted. */
const lowerBounds = ['minimum', 'exclusiveMinimum', 'minLength', 'minItems', 'minProperties']
/** Keywords that may only rise. */
const upperBounds = ['maximum', 'exclusiveMaximum', 'maxLength', 'maxItems', 'maxProperties']

/** The keywords these rules compare. */
export const valueKeywords = ['type', 'enum', 'const', 'pattern', 'uniqueItems', 'required', ...lowerBounds, ...upperBounds]

const typesOf = schema => (schema.type === undefined ? undefined : [schema.type].flat())

/** A type the release allowed that is no longer allowed (an integer still is where any number is). */
function typeProblems(before, after, at) {
  const old = typesOf(before)
  const now = typesOf(after)
  if (!now) return []
  if (!old) return [problem(at, `type added: ${now.join(' | ')}`)]
  const lost = old.filter(type => !now.includes(type) && !(type === 'integer' && now.includes('number')))
  if (!lost.length) return []
  if (lost.length === 1 && lost[0] === 'null') return [problem(at, `null is no longer allowed: type ${now.join(' | ')}`)]
  return [problem(at, `type changed from ${old.join(' | ')} to ${now.join(' | ')}`)]
}

function valueProblems(before, after, at) {
  const problems = []
  if (after.enum && !before.enum) problems.push(problem(at, `enum added: ${json(after.enum)}`))
  if (after.enum && before.enum) {
    const kept = new Set(after.enum.map(json))
    const removed = before.enum.map(json).filter(value => !kept.has(value))
    if (removed.length) problems.push(problem(at, `enum ${removed.length > 1 ? 'values' : 'value'} ${removed.join(', ')} removed`))
  }
  if ('const' in after && !('const' in before)) problems.push(problem(at, `const added: ${json(after.const)}`))
  if ('const' in after && 'const' in before && json(after.const) !== json(before.const)) {
    problems.push(problem(at, `const changed from ${json(before.const)} to ${json(after.const)}`))
  }
  return problems
}

/** Each of `keys` added, or moved the way that rejects more: `tighter(old, now)` says whether `now` does. */
function boundProblems(before, after, at, keys, tighter, moved) {
  return keys.flatMap(key => {
    if (after[key] === undefined) return []
    if (before[key] === undefined) return [problem(at, `${key} added: ${after[key]}`)]
    return tighter(before[key], after[key]) ? [problem(at, `${key} ${moved} from ${before[key]} to ${after[key]}`)] : []
  })
}

function constraintProblems(before, after, at) {
  const problems = [
    ...boundProblems(before, after, at, lowerBounds, (old, now) => now > old, 'raised'),
    ...boundProblems(before, after, at, upperBounds, (old, now) => now < old, 'lowered'),
  ]
  if (after.pattern !== undefined && before.pattern === undefined) problems.push(problem(at, `pattern added: ${after.pattern}`))
  if (after.pattern !== undefined && before.pattern !== undefined && after.pattern !== before.pattern) {
    problems.push(problem(at, `pattern changed from ${before.pattern} to ${after.pattern}`))
  }
  if (after.uniqueItems === true && before.uniqueItems !== true) problems.push(problem(at, 'uniqueItems added'))
  return problems
}

/** Each property `after` requires that `before` didn't, at the property's location under `at`. */
function requiredProblems(before, after, at) {
  const required = new Set(before.required ?? [])
  return (after.required ?? [])
    .filter(name => !required.has(name))
    .map(name => problem(`${at}/properties/${String(name).replaceAll('~', '~0').replaceAll('/', '~1')}`, 'newly required'))
}

/** Each problem with the value keywords of the schema at `at`, `after`, that `before`'s didn't have. */
export function keywordProblems(before, after, at) {
  return [
    ...requiredProblems(before, after, at),
    ...typeProblems(before, after, at),
    ...valueProblems(before, after, at),
    ...constraintProblems(before, after, at),
  ]
}
