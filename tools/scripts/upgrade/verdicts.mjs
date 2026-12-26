// What the upgrade test (tools/scripts/upgrade.mjs) reads from comparisons and extractions, and how it judges them.
// Pure functions over parsed JSON, so they are tested without a CLI.

/** The data paths listed for each differing item, at most: enough to name the fact, short enough to read. */
export const PATHS_PER_ITEM = 6

/** The characters of a value a report shows, at most. */
const VALUE_LENGTH = 60

/**
 * The verdict of every change that isn't `unchanged` in a comparison document (`projections compare --json`), keyed
 * `<collection> <id>`: its status and correspondence, and, when the comparator classifies it (`api-compatibility`'s
 * `metadata.compatibility.changes`), its level and rule. Two comparisons with the same verdicts agree on every change.
 */
export function verdicts(document) {
  const comparison = document.comparison
  const classified = comparison.metadata?.compatibility?.changes ?? {}
  const result = {}
  for (const change of comparison.changes) {
    const classification = classified[change.id]
    if (change.status === 'unchanged' && classification === undefined) continue
    const verdict = {status: change.status, correspondence: change.correspondence}
    if (classification !== undefined) {
      verdict.level = classification.level
      verdict.rule = classification.rule
    }
    result[`${change.collection} ${change.id}`] = verdict
  }
  return result
}

/** A verdict in words: `modified (unknown, printed)`, or `no change` for none. */
export function describe(verdict) {
  if (verdict === undefined) return 'no change'
  if (verdict.level === undefined) return verdict.status
  if (verdict.rule === undefined) return `${verdict.status} (${verdict.level})`
  return `${verdict.status} (${verdict.level}, ${verdict.rule})`
}

/** The keys whose verdicts differ between `expected` and `actual`, with both verdicts, in key order. */
export function disagreements(expected, actual) {
  const keys = [...new Set([...Object.keys(expected), ...Object.keys(actual)])].toSorted()
  return keys
    .filter(key => JSON.stringify(expected[key]) !== JSON.stringify(actual[key]))
    .map(key => ({key, expected: expected[key], actual: actual[key]}))
}

const isObject = value => typeof value === 'object' && value !== null && !Array.isArray(value)

/**
 * The paths under which `before` and `after` differ, each as `{path, before, after}` with `undefined` for a side that
 * doesn't have it: objects are walked key by key, anything else compares whole. A path present on one side only is
 * the evidence the upgrade test reports for a fact an older extractor didn't record.
 */
export function differences(before, after, path = []) {
  if (isObject(before) && isObject(after)) {
    const keys = [...new Set([...Object.keys(before), ...Object.keys(after)])].toSorted()
    return keys.flatMap(key => differences(before[key], after[key], [...path, key]))
  }
  if (JSON.stringify(before) === JSON.stringify(after)) return []
  return [{path: path.join('.'), before, after}]
}

/** A value for a one-line report: JSON, cut short, or `absent`. */
function brief(value) {
  if (value === undefined) return 'absent'
  const text = JSON.stringify(value)
  if (text.length <= VALUE_LENGTH) return text
  return `${text.slice(0, VALUE_LENGTH - 1)}…`
}

/** One line per differing path, the first PATHS_PER_ITEM: `data.contract.printed: absent → "x"`. */
export function describeDifferences(found) {
  const lines = found.slice(0, PATHS_PER_ITEM).map(({path, before, after}) => `${path}: ${brief(before)} → ${brief(after)}`)
  if (found.length > PATHS_PER_ITEM) lines.push(`… and ${found.length - PATHS_PER_ITEM} more`)
  return lines
}

/** A saved extraction document's items by `<collection> <id>`. */
export function items(document) {
  const extraction = document.extraction
  const result = new Map()
  for (const collection of ['entities', 'relationships']) {
    for (const item of extraction[collection] ?? []) result.set(`${collection} ${item.id}`, item)
  }
  return result
}

/**
 * The known failures' ratchet: each failure must be listed and each listed failure must still fail. `failures` and
 * `known` are `{extractor, check}` lists (`known`'s with a `reason`); `ran` holds the `<extractor> <check>` keys that
 * ran, so a known failure whose case was skipped (a missing toolchain) is neither confirmed nor stale. Returns the
 * problems, each a sentence.
 */
export function ratchet(failures, known, ran) {
  const key = ({extractor, check}) => `${extractor} ${check}`
  const listed = new Set(known.map(key))
  const failed = new Set(failures.map(key))
  const problems = []
  for (const entry of known) {
    if (typeof entry.reason !== 'string' || entry.reason.trim() === '') {
      problems.push(`known.json: ${key(entry)} has no reason: say why it fails`)
    }
  }
  for (const failure of failures) {
    if (!listed.has(key(failure))) problems.push(`${key(failure)} fails and isn't in known.json`)
  }
  for (const entry of known) {
    if (ran.has(key(entry)) && !failed.has(key(entry))) {
      problems.push(`${key(entry)} passes now: remove it from known.json (the list only shrinks)`)
    }
  }
  return problems
}
