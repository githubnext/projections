// An extraction's fluency (docs/contracts/fluency.md): the level it states for each schema and vocabulary it follows
// that has facts, and the facts of those levels its stages didn't record, from the fact table every SDK shares.
import {type Fact, facts} from './constants/contract.generated.ts'
import {say} from './messages.ts'

/** A fact's path: its keys under `data`, passing through lists of values, such as `["contract", "sealed"]`. */
export type FactPath = readonly string[]

/** What an extraction states of its fluency: the fields `result()` writes, each left out when it has none. */
export interface Fluency {
  /** The level it writes for each schema and vocabulary it follows that has facts. */
  fluency?: Record<string, number>
  /** The facts of those levels that no stage recorded, in order of path. */
  unrecorded?: string[][]
}

/** Whether two paths are the same. */
const same = (a: FactPath, b: FactPath) => a.length === b.length && a.every((key, index) => key === b[index])

/** Orders paths key by key, by UTF-16 code units, as the Engine does: a path before the longer ones it begins. */
function byPath(a: FactPath, b: FactPath): number {
  for (const [index, key] of a.entries()) {
    const other = b[index]
    if (other === undefined) return 1
    else if (key < other) return -1
    else if (key > other) return 1
  }
  return a.length - b.length
}

/**
 * The `fluency` and `unrecorded` an extraction of `schema`, following `vocabularies`, states when its stages recorded
 * the facts at `recorded` (`Context.recorded`, the facts of the stages that ran): the current level of the schema and
 * each vocabulary with facts, and every fact of them not recorded. Spread it into `result()`. Nothing when none has
 * facts. Throws when a recorded path names no fact of them, which a typo would.
 */
export function fluency(schema: string, vocabularies: readonly string[] = [], recorded: readonly FactPath[] = []): Fluency {
  const owners = new Set([schema, ...vocabularies])
  const known: readonly Fact[] = facts.filter(fact => owners.has(fact.owner))
  for (const path of recorded) {
    if (!known.some(fact => same(fact.path, path))) throw new RangeError(say('factUnknown', {fact: JSON.stringify(path), schema}))
  }
  const levels: Record<string, number> = {}
  for (const fact of known) levels[fact.owner] = Math.max(levels[fact.owner] ?? 0, fact.since)
  if (!Object.keys(levels).length) return {}
  const unrecorded: string[][] = []
  for (const fact of known.toSorted((a, b) => byPath(a.path, b.path))) {
    const last = unrecorded.at(-1)
    if (!recorded.some(path => same(fact.path, path)) && !(last && same(last, fact.path))) unrecorded.push([...fact.path])
  }
  if (!unrecorded.length) return {fluency: levels}
  return {fluency: levels, unrecorded}
}
