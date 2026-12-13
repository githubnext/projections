import assert from 'node:assert/strict'
import {spawnSync} from 'node:child_process'
import {realpathSync} from 'node:fs'
import test from 'node:test'
import {fileURLToPath} from 'node:url'
import {compose} from '@githubnext/projections-sdk/decomposition/testing'
import {
  analyze,
  defaults,
  PASS_LAYERS,
  PASS_PROVISIONS,
  PASS_SERVICES,
  run,
  type Analysis,
  type ExtractorContext,
  type Passes,
} from '@githubnext/projections-sdk/extractors/effect-di'
import {stores, withStores} from './effect-di/stores.ts'

const fixture = fileURLToPath(new URL('fixtures/effect-shop/', import.meta.url))
// The repository's root, where the workspace installs `typescript` and `effect`, as a project's checkout would.
const checkout = realpathSync(fileURLToPath(new URL('../../../', import.meta.url)))

/** The extractor request for the shop, as the runner gives it. */
const request = {
  protocolVersion: 0,
  projection: {id: 'services', definition: {id: 'services', extractor: 'effect-di', renderer: 'dependency-injection', inputs: {}}},
  repository: {
    root: fixture,
    mode: 'materialized',
    revision: {kind: 'commit', commit: 'fixture', ref: 'HEAD', dirty: false},
  },
  capabilities: {trusted: false, network: false},
} as const

const context = (): ExtractorContext => ({
  extractor: 'effect-di',
  files: ['shop.ts', 'tsconfig.json'],
  toolchain: {checkout},
  input: structuredClone(request),
})

const extract = async (passes: Passes<Analysis>) => run(await analyze(context()), passes)

test('the shop convention adds its stores and keeps every item of the built-in', async () => {
  const {builtIn, extraction, added} = await compose({
    builtIn: () => extract(defaults()),
    extend: () => extract(withStores({})),
  })
  assert.deepEqual(
    builtIn.entities.filter(item => item.kind === 'service').map(item => item.id),
    ['service:shop%2FCheckout', 'service:shop%2FOrders', 'service:shop%2FStores'],
  )
  assert.ok(builtIn.entities.some(item => item.kind === 'registration'))
  assert.deepEqual(added, [
    'ownsStore:service:shop%2FOrders->store:orders',
    'ownsStore:service:shop%2FStores->store:stores',
    'store:orders',
    'store:stores',
  ])
  assert.deepEqual(
    extraction.entities.find(item => item.id === 'store:orders'),
    {
      id: 'store:orders',
      kind: 'store',
      label: 'orders',
      data: {name: 'orders'},
    },
  )
  assert.deepEqual(extraction.vocabularies, builtIn.vocabularies)
})

test('the default composition names its passes, and extensions keep to their own namespaces', async () => {
  assert.deepEqual(
    defaults().passes.map(pass => pass.name),
    [PASS_SERVICES, PASS_PROVISIONS, PASS_LAYERS],
  )
  const claims = defaults().after(PASS_SERVICES, {
    name: 'claims',
    run(flow) {
      flow.graph.draw({id: 'service:shop%2FOrders', kind: 'service', label: 'Orders'})
    },
  })
  await assert.rejects(extract(claims), (error: unknown) => {
    assert.ok(error instanceof Error && error.cause instanceof RangeError)
    assert.match(error.cause.message, /reserved/u)
    return true
  })
  assert.throws(() => withStores({}).after(PASS_LAYERS, stores), /unique/u)
})

test('main runs the extension as a custom extractor', () => {
  const script = `import {main} from '@githubnext/projections-sdk/extractors/effect-di'
import {withStores} from ${JSON.stringify(fileURLToPath(new URL('effect-di/stores.ts', import.meta.url)))}
await main(withStores)`
  const ran = spawnSync(process.execPath, ['--input-type=module', '--eval', script], {
    cwd: fixture,
    input: JSON.stringify({...request, repository: {...request.repository, checkout}}),
    encoding: 'utf8',
  })
  assert.equal(ran.status, 0, ran.stderr)
  const extraction: unknown = JSON.parse(ran.stdout)
  assert.ok(typeof extraction === 'object' && extraction !== null && 'schema' in extraction && 'entities' in extraction)
  assert.equal(extraction.schema, 'architecture/v0')
  const ids = Array.isArray(extraction.entities) ? extraction.entities.map((item: {id?: unknown}) => item.id) : []
  assert.ok(ids.includes('store:stores'))
  assert.ok(ids.includes('service:shop%2FCheckout'))
})
