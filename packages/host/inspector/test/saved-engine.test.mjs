import {test} from 'node:test'
import assert from 'node:assert/strict'
import {readFile} from 'node:fs/promises'
import {createWasmEngine, EngineTransportError} from '@githubnext/projections-engine/browser'
import {loadArtifact} from '@githubnext/projections-engine/artifacts'
import {targetDigests} from '@githubnext/projections-host'
import {savedEngine} from '../dist/ui/export/saved-engine.js'

const fixture = new URL('../../../../examples/mermaid/test/fixtures/services.comparison.json', import.meta.url)
const json = await readFile(fixture, 'utf8')
const document = JSON.parse(json)
const wasm = name => readFile(new URL(import.meta.resolve(`@githubnext/projections-engine/${name}.wasm`)))
const engine = await createWasmEngine({module: await wasm('engine')}, {module: await wasm('default-comparator')})
// What the CLI's Engine answers as it writes the page.
const answers = {
  pairing: await engine.pair(document.before, document.after),
  attribution: await engine.attribute(document.before, document.after),
  review: await engine.review(document.comparison),
  canonical: [
    (await engine.canonicalize(document.before.extraction)).canonical,
    (await engine.canonicalize(document.after.extraction)).canonical,
  ],
}

test('a page with its Engine’s answers loads its comparison as the Engine does', async () => {
  const saved = savedEngine(document, answers)
  const loaded = await loadArtifact(json, {engine: saved, comparisons: 'saved'})
  assert.deepEqual(loaded, await loadArtifact(json, {engine, comparisons: 'saved'}))
  assert.deepEqual(await saved.review(loaded.comparison), answers.review)
})

test('a page with its Engine’s answers refuses anything about another document', async () => {
  const saved = savedEngine(document, answers)
  const other = structuredClone(document)
  other.after.extraction.entities.pop()
  const refusals = [
    saved.parseJson(JSON.stringify(other)),
    saved.digest(other.after.extraction),
    saved.validateComparison(other.before.extraction, other.after.extraction, other.comparison),
    saved.pair(other.before, other.after),
    saved.attribute(other.before, other.after),
    saved.compare(document.before.extraction, document.after.extraction),
  ]
  for (const refusal of refusals) await assert.rejects(refusal, EngineTransportError)
})

test('a framing page’s item digests are taken over the canonical text the CLI’s Engine wrote, and none without it', async () => {
  const entity = document.after.extraction.entities[0]
  const targets = [
    {kind: 'entity', id: entity.id, side: 'after'},
    {kind: 'entity', id: entity.id, side: 'after', path: `/${Object.keys(entity.data)[0]}`},
  ]
  const expected = await targetDigests(engine, document.after.extraction, targets)
  assert.ok(
    expected.every(digest => /^sha256:[0-9a-f]{64}$/u.test(digest ?? '')),
    String(expected),
  )
  assert.deepEqual(await targetDigests(savedEngine(document, answers), document.after.extraction, targets), expected)
  const {canonical: _, ...withoutCanonical} = answers
  await assert.rejects(targetDigests(savedEngine(document, withoutCanonical), document.after.extraction, targets), EngineTransportError)
})
