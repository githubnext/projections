import assert from 'node:assert/strict'
import {cpSync, realpathSync} from 'node:fs'
import {createRequire} from 'node:module'
import path from 'node:path'
import test, {type TestContext} from 'node:test'
import {fileURLToPath} from 'node:url'
import {
  ANALYSIS,
  type AnalysisMode,
  extract,
  type Extraction,
  type ExtractorContext,
  UNRESOLVED_FACT,
} from '@githubnext/projections-sdk/extractors/typescript-public-api'
import {scratch, writeFiles} from './typescript-public-api/package.ts'
import {FIXTURES, type Files, type Fixture, type Outcome} from './typescript-public-api/syntax-first.ts'

// The repository's root, where the workspace installs `typescript`, as a project's checkout would.
const repositoryCheckout = realpathSync(fileURLToPath(new URL('../../../', import.meta.url)))

/**
 * A checkout of a fixture's own (`lent`), holding its files and the workspace's `typescript`, copied as a package
 * manager installs it: the extractor refuses a compiler that resolves outside the checkout.
 */
function lendingCheckout(t: TestContext, fixture: Fixture & {lent: Files}): string {
  const directory = scratch(t, `syntax-first-${fixture.id}-checkout-`)
  writeFiles(directory, fixture.lent)
  const compiler = path.dirname(createRequire(import.meta.url).resolve('typescript/package.json'))
  cpSync(compiler, path.join(directory, 'node_modules/typescript'), {recursive: true})
  return directory
}

/** The request for a fixture written at `root`: its tracked files, outside `node_modules`, and its inputs. */
function contextFor(root: string, fixture: Fixture, checkout: string): ExtractorContext {
  const inputs = fixture.inputs ?? {entrypoints: {'.': 'src/index.ts'}}
  return {
    extractor: 'typescript-public-api',
    files: Object.keys(fixture.files).filter(file => !file.startsWith('node_modules/')),
    toolchain: {checkout},
    input: {
      protocolVersion: 0,
      projection: {id: 'api', definition: {id: 'api', extractor: 'typescript-public-api', renderer: 'api', inputs}},
      repository: {root, mode: 'materialized', revision: {kind: 'commit', commit: 'fixture', ref: 'HEAD', dirty: false}},
      capabilities: {trusted: false, network: false},
    },
  }
}

/** A fixture's extraction under `mode`, or what failed. */
async function outcome(root: string, fixture: Fixture, mode: AnalysisMode, checkout: string): Promise<Extraction | Error> {
  try {
    return await extract(contextFor(root, fixture, checkout), undefined, {mode})
  } catch (error) {
    return error instanceof Error ? error : new Error(String(error))
  }
}

/** The most a fixture's two extractions may take: far more than any does, far less than an exponential one. */
const FIXTURE_TIMEOUT_MS = 120_000

const outcomeOf = (result: Extraction | Error): Outcome => (result instanceof Error ? 'fails' : 'extracts')

const isRecord = (value: unknown): value is Record<string, unknown> => typeof value === 'object' && value !== null && !Array.isArray(value)

/** An entity's ID after the package and subpath, each part decoded (`* from "zod"`, `Options:instance:app`). */
const localId = (id: string): string => id.split(':').slice(3).map(decodeURIComponent).join(':')

/** Each entity's signature, by its ID after the package and subpath. */
const signatures = (extraction: Extraction): Map<string, unknown> =>
  new Map(extraction.entities.map(entity => [localId(entity.id), entity.data?.signature]))

/** The marks of an extraction's entities, by their ID after the package and subpath. */
function marks(extraction: Extraction): Record<string, unknown> {
  return Object.fromEntries(
    extraction.entities.flatMap(entity => {
      const contract = entity.data?.contract
      const native = isRecord(contract) ? contract.native : undefined
      const marked = isRecord(native) ? native[UNRESOLVED_FACT] : undefined
      return marked === undefined ? [] : [[localId(entity.id), marked]]
    }),
  )
}

for (const fixture of FIXTURES) {
  // A bounded run: the nested-types fixture took minutes when every expansion was rendered again (seconds now).
  test(`syntax first: ${fixture.title} (${fixture.id})`, {timeout: FIXTURE_TIMEOUT_MS}, async t => {
    const root = scratch(t, `syntax-first-${fixture.id}-`)
    writeFiles(root, fixture.files)
    const {lent} = fixture
    const checkout = lent === undefined ? repositoryCheckout : lendingCheckout(t, {...fixture, lent})
    const checked = await outcome(root, fixture, ANALYSIS.checked, checkout)
    const syntaxFirst = await outcome(root, fixture, ANALYSIS.syntaxFirst, checkout)
    assert.equal(outcomeOf(checked), fixture.checked, `checked: ${checked instanceof Error ? checked.message : 'extracted'}`)
    assert.equal(
      outcomeOf(syntaxFirst),
      fixture.syntaxFirst,
      `syntax first: ${syntaxFirst instanceof Error ? syntaxFirst.message : 'extracted'}`,
    )
    if (syntaxFirst instanceof Error) return
    // Every declaration that uses a type that didn't resolve is marked with its names, and nothing else is.
    assert.deepEqual(marks(syntaxFirst), fixture.marked ?? {})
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
