// A variance in .considered.yaml is a ceiling on one file's metric, and it only steps down: `considered check --json`
// reports every variance it applied with the file's actual value, and a variance whose ceiling is above that value, or
// that no longer applies (the file is back within the standard, excluded or gone), is stale. tools/scripts/considered.mjs
// fails on a stale variance, and `node tools/scripts/considered.mjs lower` lowers or removes it.
import {Alias, isAlias, parse, parseDocument, visit} from 'yaml'

export const lowerCommand = 'node tools/scripts/considered.mjs lower'

/** .considered.yaml's text, parsed. */
export const configuration = text => parse(text)

/**
 * The variances in `config` (.considered.yaml, parsed) whose ceiling isn't what `report` (`considered check --json`)
 * measured: `actual` is undefined for one that no longer applies.
 */
export function staleVariances(config, report) {
  // Considered reports a file within its variance under `variances`, and one past it under `violations`.
  const measured = [...(report.variances ?? []), ...(report.violations ?? [])]
  const applied = new Map(measured.map(variance => [`${variance.subject}\0${variance.metric}`, variance.actual]))
  const stale = []
  for (const [subject, variance] of Object.entries(config?.variances ?? {})) {
    for (const [metric, approved] of Object.entries(variance?.metrics ?? {})) {
      const actual = applied.get(`${subject}\0${metric}`)
      if (actual === undefined) stale.push({subject, metric, approved})
      else if ((approved.max !== undefined && actual < approved.max) || (approved.min !== undefined && actual > approved.min)) {
        stale.push({subject, metric, approved, actual})
      }
    }
  }
  return stale
}

/** One `path: message` line for a stale variance. */
export function describe({subject, metric, approved, actual}) {
  if (actual === undefined) {
    return `${subject}: its ${metric} variance no longer applies (the file is within the standard, excluded or gone); remove it with ${lowerCommand}`
  }
  const [bound, ceiling] = approved.max === undefined ? ['min', approved.min] : ['max', approved.max]
  return `${subject}: ${metric} is ${actual}, but its variance allows ${bound} ${ceiling}; step it down with ${lowerCommand}`
}

export const formatCommand = 'node tools/scripts/considered.mjs format'

/**
 * Sorts `document`'s variances by path and puts a blank line before each: a change to one variance then never touches
 * the lines of another, so two pull requests that change neighboring variances merge without a conflict.
 */
function layOut(document) {
  const variances = document.get('variances')
  if (!variances?.items) return
  variances.items.sort((a, b) => (String(a.key) < String(b.key) ? -1 : Number(String(a.key) > String(b.key))))
  for (const [index, item] of variances.items.entries()) {
    if (item.key && typeof item.key === 'object') item.key.spaceBefore = index > 0
  }
  anchorFirst(variances)
}

/**
 * Moves each anchor in `collection` to its first use in document order, where sorting may have put one of its aliases
 * before it: YAML can only refer to an anchor after it. The anchored value takes the first alias's place, and an alias
 * takes its own.
 */
function anchorFirst(collection) {
  const uses = []
  visit(collection, {
    Pair(_, pair) {
      const value = pair.value
      if (isAlias(value)) uses.push({pair, name: value.source})
      else if (value && typeof value === 'object' && value.anchor) uses.push({pair, name: value.anchor, anchored: value})
    },
  })
  const anchoredBy = new Map(uses.filter(use => use.anchored).map(use => [use.name, use]))
  const seen = new Set()
  for (const use of uses) {
    if (seen.has(use.name)) continue
    seen.add(use.name)
    const anchor = anchoredBy.get(use.name)
    if (use.anchored || !anchor) continue
    use.pair.value = anchor.anchored
    anchor.pair.value = new Alias(use.name)
  }
}

/** `text` (.considered.yaml) laid out: its variances sorted by path, a blank line before each, comments kept. */
export function layout(text) {
  const document = parseDocument(text)
  layOut(document)
  return document.toString({lineWidth: 0})
}

/** A line that says `text` isn't laid out, or undefined when it is. */
export function layoutProblem(text) {
  if (layout(text) === text) return undefined
  return `.considered.yaml: its variances must be sorted by path with a blank line before each, so changes to neighboring variances don't conflict; lay it out with ${formatCommand}`
}

/** `text` (.considered.yaml) with each stale variance set to its file's actual value, or removed, comments kept. */
export function lower(text, stale) {
  const document = parseDocument(text)
  for (const {subject, metric, approved, actual} of stale) {
    const path = ['variances', subject, 'metrics', metric]
    if (actual === undefined) document.deleteIn(path)
    else document.setIn([...path, approved.max === undefined ? 'min' : 'max'], actual)
    if (document.getIn(['variances', subject, 'metrics'])?.items.length === 0) document.deleteIn(['variances', subject])
  }
  layOut(document)
  return document.toString({lineWidth: 0})
}
