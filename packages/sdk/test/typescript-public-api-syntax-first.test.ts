import assert from 'node:assert/strict'
import test from 'node:test'
import {ANALYSIS, type Extraction, UNRESOLVED_FACT} from '@githubnext/projections-sdk/extractors/typescript-public-api'
import {FIXTURES, type Outcome} from './typescript-public-api/syntax-first.ts'
import {REVIEW_FIXTURES} from './typescript-public-api/syntax-first-review.ts'
import {AMBIENT_FIXTURES} from './typescript-public-api/syntax-first-ambient.ts'
import {HUNT_FIXTURES} from './typescript-public-api/syntax-first-hunt.ts'
import {afterPackage, extracted, lendingCheckout, repositoryCheckout} from './typescript-public-api/syntax-first-context.ts'

/** The most a fixture's two extractions may take: far more than any does, far less than an exponential one. */
const FIXTURE_TIMEOUT_MS = 120_000

const outcomeOf = (result: Extraction | Error): Outcome => (result instanceof Error ? 'fails' : 'extracts')

const isRecord = (value: unknown): value is Record<string, unknown> => typeof value === 'object' && value !== null && !Array.isArray(value)

/** An entity's ID after the package and subpath, each part decoded (`* from "zod"`, `Options:instance:app`). */
const localId = (id: string): string => id.split(':').slice(3).map(decodeURIComponent).join(':')

/** Every entity an extraction draws, by subpath, each by its ID after the package and subpath, in order. */
function idsBySubpath(extraction: Extraction): Record<string, string[]> {
  const ids: Record<string, string[]> = {}
  for (const entity of extraction.entities) {
    const [subpath = '', ...rest] = afterPackage(entity.id).split(':')
    ids[subpath] = [...(ids[subpath] ?? []), rest.join(':')].toSorted()
  }
  return ids
}

/** Each entity's signature, by its ID after the package and subpath. */
const signatures = (extraction: Extraction): Map<string, unknown> =>
  new Map(extraction.entities.map(entity => [localId(entity.id), entity.data?.signature]))

/** A `contract.native` fact of an extraction's entities, by their ID after the package and subpath. */
function natives(extraction: Extraction, fact: string): Record<string, unknown> {
  return Object.fromEntries(
    extraction.entities.flatMap(entity => {
      const contract = entity.data?.contract
      const native = isRecord(contract) ? contract.native : undefined
      const value = isRecord(native) ? native[fact] : undefined
      return value === undefined ? [] : [[localId(entity.id), value]]
    }),
  )
}

/** The marks of an extraction's entities, by their ID after the package and subpath. */
const marks = (extraction: Extraction): Record<string, unknown> => natives(extraction, UNRESOLVED_FACT)

/** What an extraction records missing, and what its entities record they reach that those could add to. */
const ambientOf = (extraction: Extraction): {missing: unknown; ambient: Record<string, unknown>} => ({
  missing: extraction.metadata?.missingAmbient ?? [],
  ambient: natives(extraction, 'ambient'),
})

for (const fixture of [...FIXTURES, ...REVIEW_FIXTURES, ...AMBIENT_FIXTURES, ...HUNT_FIXTURES]) {
  // A bounded run: the nested-types fixture took minutes when every expansion was rendered again (seconds now).
  test(`syntax first: ${fixture.title} (${fixture.id})`, {timeout: FIXTURE_TIMEOUT_MS}, async t => {
    const {lent} = fixture
    const checkout = lent === undefined ? repositoryCheckout : lendingCheckout(t, fixture.id, lent)
    const checked = await extracted(t, fixture.id, fixture.files, fixture.inputs, ANALYSIS.checked, checkout)
    const syntaxFirst = await extracted(t, fixture.id, fixture.files, fixture.inputs, ANALYSIS.syntaxFirst, checkout)
    assert.equal(outcomeOf(checked), fixture.checked, `checked: ${checked instanceof Error ? checked.message : 'extracted'}`)
    assert.equal(
      outcomeOf(syntaxFirst),
      fixture.syntaxFirst,
      `syntax first: ${syntaxFirst instanceof Error ? syntaxFirst.message : 'extracted'}`,
    )
    if (syntaxFirst instanceof Error) return
    // Every entity it draws, those beside what didn't resolve too: none lost, none invented.
    assert.ok(fixture.ids, 'a fixture syntax first extracts lists every entity it draws (`ids`)')
    assert.deepEqual(
      idsBySubpath(syntaxFirst),
      Object.fromEntries(Object.entries(fixture.ids).map(([subpath, ids]) => [subpath, ids.toSorted()])),
    )
    // Every declaration that uses a type that didn't resolve is marked with its names, and nothing else is.
    assert.deepEqual(marks(syntaxFirst), fixture.marked ?? {})
    // What isn't there is recorded, with every declaration it could add to, and nothing else is, read either way.
    const expected = {missing: fixture.missingAmbient ?? [], ambient: fixture.ambient ?? {}}
    assert.deepEqual(ambientOf(syntaxFirst), expected)
    if (!(checked instanceof Error)) assert.deepEqual(ambientOf(checked), expected)
    const limitations = syntaxFirst.metadata?.limitations
    const said =
      Array.isArray(limitations) &&
      limitations.some(item => typeof item === 'string' && item.includes(`contract.native.${UNRESOLVED_FACT}`))
    assert.equal(said, Object.keys(fixture.marked ?? {}).length > 0)
    const written = signatures(syntaxFirst)
    for (const [id, signature] of Object.entries(fixture.signatures ?? {})) assert.equal(written.get(id), signature, id)
    // Where both extract, they draw the same declarations under the same IDs, and some write them the same.
    if (!(checked instanceof Error)) {
      assert.deepEqual(
        syntaxFirst.entities.map(entity => entity.id),
        checked.entities.map(entity => entity.id),
      )
      const reference = signatures(checked)
      for (const id of fixture.sameAsChecked ?? []) assert.equal(written.get(id), reference.get(id), id)
    }
  })
}
