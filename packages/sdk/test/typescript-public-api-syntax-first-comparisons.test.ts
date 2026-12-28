import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import test from 'node:test'
import {createRulesRuntime} from '@githubnext/projections-comparator-runtime'
import {ANALYSIS, type AnalysisMode, type Extraction, type Json} from '@githubnext/projections-sdk/extractors/typescript-public-api'
import {COMPARISONS, type Comparison} from './typescript-public-api/syntax-first-review.ts'
import {AMBIENT_COMPARISONS} from './typescript-public-api/syntax-first-ambient.ts'
import {
  FIFTH_HUNT_COMPARISONS,
  FOURTH_HUNT_COMPARISONS,
  HUNT_COMPARISONS,
  REVIEW_HUNT_COMPARISONS,
  SECOND_HUNT_COMPARISONS,
  THIRD_HUNT_COMPARISONS,
} from './typescript-public-api/syntax-first-hunt.ts'
import {afterPackage, extracted, lendingCheckout, repositoryCheckout} from './typescript-public-api/syntax-first-context.ts'

const runtime = createRulesRuntime()
const rules = new Uint8Array(
  readFileSync(new URL('../../comparators/api-compatibility/api-compatibility.comparator.yaml', import.meta.url)),
)

/** The most a comparison's extractions may take. */
const COMPARISON_TIMEOUT_MS = 120_000

const isRecord = (value: unknown): value is Record<string, unknown> => typeof value === 'object' && value !== null && !Array.isArray(value)

/** Whether a value read from an extraction is JSON, as every value in one is. */
const isJson = (value: unknown): value is Json => value !== undefined && typeof value !== 'function'

/** `value[key]` when `value` is an object, or nothing. */
const field = (value: unknown, key: string): unknown => (isRecord(value) ? value[key] : undefined)

/** An extraction as the comparator reads one: without its warnings, which travel beside it. */
function artifact(extraction: Extraction): Extraction {
  const {warnings: _, ...rest} = extraction as Extraction & {warnings?: unknown}
  return rest
}

/** An extraction as one from before `facts` were recorded writes it: each left out of every `contract.native`. */
function older(extraction: Extraction, facts: readonly string[]): Extraction {
  const entities = extraction.entities.map(entity => {
    const contract = entity.data?.contract
    const native = field(contract, 'native')
    if (!isRecord(contract) || !isRecord(native)) return entity
    const kept: Record<string, Json> = {}
    for (const [name, value] of Object.entries(native)) if (!facts.includes(name) && isJson(value)) kept[name] = value
    return {...entity, data: {...entity.data, contract: {...contract, native: kept}}}
  })
  return {...extraction, entities}
}

/** Each entity change api-compatibility classifies, by its ID after the package, with its level. */
async function levels(before: Extraction, after: Extraction): Promise<Record<string, string>> {
  const output: unknown = await runtime.compare(rules, {protocolVersion: 0, before, after, baseline: {}, options: {}})
  const changes = field(field(field(output, 'metadata'), 'compatibility'), 'changes')
  return Object.fromEntries(
    Object.entries(isRecord(changes) ? changes : {}).flatMap(([id, change]) => {
      const level = field(change, 'level')
      return typeof level === 'string' && !id.startsWith('contains:') ? [[afterPackage(id), level]] : []
    }),
  )
}

/** The analyses a comparison reads its before and after sides with, each pair a test: the same one, or checked then syntax first. */
function readings(comparison: Comparison): (readonly [AnalysisMode, AnalysisMode])[] {
  if (comparison.mixed) return [[ANALYSIS.checked, ANALYSIS.syntaxFirst]]
  else return (comparison.modes ?? [ANALYSIS.syntaxFirst]).map(mode => [mode, mode] as const)
}

for (const comparison of [
  ...COMPARISONS,
  ...AMBIENT_COMPARISONS,
  ...HUNT_COMPARISONS,
  ...SECOND_HUNT_COMPARISONS,
  ...THIRD_HUNT_COMPARISONS,
  ...FOURTH_HUNT_COMPARISONS,
  ...FIFTH_HUNT_COMPARISONS,
  ...REVIEW_HUNT_COMPARISONS,
]) {
  for (const [first, second] of readings(comparison)) {
    const mode = first === second ? first : `${first} then ${second}`
    test(`syntax first, compared: ${comparison.title} (${comparison.id}, ${mode})`, {timeout: COMPARISON_TIMEOUT_MS}, async t => {
      const {lent} = comparison
      const checkout = lent === undefined ? repositoryCheckout : lendingCheckout(t, comparison.id, lent)
      const read = (files: typeof comparison.before, analysis: AnalysisMode) =>
        extracted(t, comparison.id, files, comparison.inputs, analysis, checkout)
      const [before, after] = await Promise.all([read(comparison.before, first), read(comparison.after, second)])
      if (before instanceof Error) throw before
      if (after instanceof Error) throw after
      const earlier = older(artifact(before), comparison.older ?? [])
      assert.deepEqual(await levels(earlier, artifact(after)), comparison.changes)
    })
  }
}
