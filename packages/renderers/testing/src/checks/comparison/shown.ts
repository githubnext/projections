// The check that a modified item shows what changed in it, in diff mode: its old and new values or members.
import type {Comparison, Entity, Extraction, Relationship} from '@githubnext/projections-schemas'
import {Skip, limit, type Checks} from '../support.js'
import {requireDiff} from './diff.js'

const isObject = (value: unknown): value is Record<string, unknown> => typeof value === 'object' && value !== null

/** Structural equality of extracted JSON values; object key order never matters. */
function same(a: unknown, b: unknown): boolean {
  if (a === b) return true
  if (!isObject(a) || !isObject(b) || Array.isArray(a) !== Array.isArray(b)) return false
  return [...new Set([...Object.keys(a), ...Object.keys(b)])].every(key => same(a[key], b[key]))
}

/** A key as a JSON pointer writes it. */
const pointer = (key: string) => key.replaceAll('~', '~0').replaceAll('/', '~1')

/**
 * The JSON pointers at which two values differ, down to the leaves: objects by key and arrays of one length by index;
 * anything else, or arrays whose length changed, at `path` itself.
 */
function differences(a: unknown, b: unknown, path: string): string[] {
  if (same(a, b)) return []
  const lists = Array.isArray(a) && Array.isArray(b) && a.length === b.length
  const records = isObject(a) && isObject(b) && !Array.isArray(a) && !Array.isArray(b)
  if (!lists && !records) return [path]
  const entries = (value: unknown) => new Map(Object.entries(isObject(value) ? value : {}))
  const [left, right] = [entries(a), entries(b)]
  return [...new Set([...left.keys(), ...right.keys()])].flatMap(key =>
    differences(left.get(key), right.get(key), `${path}/${pointer(key)}`),
  )
}

/** What a person reads of an item: its label, its kind and its data. */
type Read = Pick<Entity, 'label' | 'kind' | 'data'> | Pick<Relationship, 'label' | 'kind' | 'data'>

/**
 * What a person reads that a modified item changed, between its one Before and one After: its label, its kind and each
 * `data` field with a difference beyond its tolerance (a leaf that differs at a path `varied` doesn't call within), by
 * name. Empty when only what no one reads
 * changed, such as where in its file it sits.
 */
export function readChanges(change: Comparison['changes'][number], before: Extraction, after: Extraction): string[] {
  const find = (extraction: Extraction, id: string | undefined): Read | undefined =>
    change.collection === 'entities'
      ? extraction.entities.find(item => item.id === id)
      : extraction.relationships.find(item => item.id === id)
  const was = find(before, change.before[0]),
    now = find(after, change.after[0])
  if (!was || !now) return []
  // A leaf's difference is judged by the nearest judgment at or above it (`/data/metrics` covers `/data/metrics/count`):
  // within tolerance, it isn't a change a person reads; a field changed beyond it still is.
  const judged = new Map((change.varied ?? []).map(item => [item.path, item.within]))
  const tolerated = (path: string) => {
    for (let at = path; at.startsWith('/data/'); at = at.slice(0, at.lastIndexOf('/'))) {
      const within = judged.get(at)
      if (within !== undefined) return within
    }
    return false
  }
  const keys = [...new Set([...Object.keys(was.data ?? {}), ...Object.keys(now.data ?? {})])].toSorted()
  return [
    ...(was.label !== now.label ? ['label'] : []),
    ...(was.kind !== now.kind ? ['kind'] : []),
    ...keys.filter(key => differences(was.data?.[key], now.data?.[key], `/data/${pointer(key)}`).some(path => !tolerated(path))),
  ]
}

export const shownChecks: Pick<Checks, 'changes-shown'> = {
  async 'changes-shown'(driver, subject, {modes}) {
    requireDiff(subject, modes)
    // Modified items, one to one, with something a person reads changed: what changed in them is theirs to show.
    const modified = subject.comparison.changes.flatMap(change => {
      if (change.status !== 'modified' || change.before.length !== 1 || change.after.length !== 1) return []
      const fields = readChanges(change, subject.before, subject.after)
      return fields.length ? [{change, fields}] : []
    })
    if (!modified.length) throw new Skip('The comparison modifies nothing a person reads: no label, kind or data field.')
    await driver.load(subject, {progress: 1, comparisonMode: 'diff'})
    await driver.measure('settle')
    const ids = [...new Set(modified.flatMap(({change}) => [change.id, ...change.before, ...change.after]))]
    const found = new Map(
      (await driver.measure<{id: string; drawn: boolean; shown: boolean}[]>('changedValues', ids)).map(item => [item.id, item]),
    )
    const failures: string[] = []
    let drawn = 0
    for (const {change, fields} of modified) {
      const own = [change.id, ...change.before, ...change.after].map(id => found.get(id))
      // An item the diff doesn't draw is diff-changes' to report (or, for a relationship, one the renderer leaves out).
      if (!own.some(item => item?.drawn)) continue
      drawn++
      if (own.some(item => item?.shown)) continue
      const noun = change.collection === 'entities' ? 'item' : 'relationship'
      failures.push(
        `The modified ${noun} "${change.id}" doesn't show what changed (${fields.join(', ')}): mark it with its old and new values (the kit's ValueChange, or <del> and <ins>) or the members its list gained and lost (data-projections-changed-value).`,
      )
      if (failures.length >= limit) break
    }
    if (!drawn) throw new Skip('The diff draws none of the modified items.')
    return failures
  },
}
