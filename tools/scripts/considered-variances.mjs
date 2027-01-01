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
  uniqueAnchors(document)
  variances.items.sort((a, b) => (String(a.key) < String(b.key) ? -1 : Number(String(a.key) > String(b.key))))
  for (const [index, item] of variances.items.entries()) {
    if (item.key && typeof item.key === 'object') item.key.spaceBefore = index > 0
  }
  anchorFirst(document)
}

/**
 * Gives each anchor in `document` a name of its own, renaming one that reuses an earlier anchor's name and the aliases
 * bound to it. YAML binds an alias to the nearest anchor of its name before it, which sorting can change; with each
 * name used once, every alias keeps the value it had.
 */
function uniqueAnchors(document) {
  const names = new Set()
  visit(document, (_, node) => {
    if (!isAlias(node) && node.anchor) names.add(node.anchor)
  })
  const bound = new Map()
  const used = new Set()
  visit(document, (_, node) => {
    if (isAlias(node)) {
      node.source = bound.get(node.source) ?? node.source
    } else if (node.anchor) {
      const original = node.anchor
      if (used.has(original)) {
        let suffix = 2
        while (names.has(`${original}-${suffix}`)) suffix += 1
        node.anchor = `${original}-${suffix}`
        names.add(node.anchor)
      }
      used.add(original)
      bound.set(original, node.anchor)
    }
  })
}

/** The comments and spacing that belong to a node's place in the document rather than to the node. */
const PLACE_PROPERTIES = ['comment', 'commentBefore', 'spaceBefore']

/**
 * Moves each anchor in `document` to its first use in document order, where sorting may have put one of its aliases
 * before it: YAML can only refer to an anchor after it. The anchored node takes the first alias's place, and an alias
 * takes its own; each place keeps its own comments. Each move only brings an anchor (and any nested in it) earlier, so
 * finding the first misplaced alias afresh after each one ends once none is left.
 */
function anchorFirst(document) {
  for (let misplaced = firstMisplaced(document); misplaced; misplaced = firstMisplaced(document)) {
    const {alias, anchored} = misplaced
    const moved = new Alias(alias.node.source)
    for (const property of PLACE_PROPERTIES) {
      moved[property] = anchored.node[property]
      anchored.node[property] = alias.node[property]
    }
    place(alias, anchored.node)
    place(anchored, moved)
  }
}

/** The first alias in `document`, in document order, that comes before its anchor, with where each of them is. */
function firstMisplaced(document) {
  const defined = new Set()
  const anchors = new Map()
  let alias
  visit(document, (key, node, path) => {
    const at = {node, key, parent: path.at(-1)}
    if (isAlias(node)) {
      if (!defined.has(node.source)) alias ??= at
    } else if (node.anchor) {
      defined.add(node.anchor)
      if (!anchors.has(node.anchor)) anchors.set(node.anchor, at)
    }
  })
  // An alias with no anchor anywhere is the file's own error, which parsing it reports.
  if (!alias || !anchors.has(alias.node.source)) return undefined
  return {alias, anchored: anchors.get(alias.node.source)}
}

/** Puts `node` where `at` was found: a pair's key or value, or an item of a collection. */
function place(at, node) {
  if (typeof at.key === 'number') at.parent.items[at.key] = node
  else at.parent[at.key] = node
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
