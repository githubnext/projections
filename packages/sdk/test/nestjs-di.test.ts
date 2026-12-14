import assert from 'node:assert/strict'
import {spawnSync} from 'node:child_process'
import {realpathSync} from 'node:fs'
import test from 'node:test'
import {fileURLToPath} from 'node:url'
import {compose} from '@githubnext/projections-sdk/decomposition/testing'
import {
  analyze,
  defaults,
  extract,
  PASS_DEPENDENCIES,
  PASS_MODULES,
  PASS_REGISTRATIONS,
  run,
  type Analysis,
  type ExtractorContext,
  type Passes,
} from '@githubnext/projections-sdk/extractors/nestjs-di'
import {queues, withQueues} from './nestjs-di/queues.ts'

const fixture = fileURLToPath(new URL('fixtures/nestjs-shop/', import.meta.url))
// The repository's root, where the workspace installs `typescript` and NestJS, as a project's checkout would.
const checkout = realpathSync(fileURLToPath(new URL('../../../', import.meta.url)))
const files = [
  'package.json',
  'tsconfig.json',
  'src/main.ts',
  'src/app.module.ts',
  'src/queues.ts',
  'src/orders/orders.module.ts',
  'src/orders/orders.service.ts',
  'src/orders/orders.worker.ts',
  'src/orders/refunds.worker.ts',
]

/** The extractor request for the shop, as the runner gives it: trusted, since nestjs-di runs the application's code. */
const request = {
  protocolVersion: 0,
  projection: {id: 'services', definition: {id: 'services', extractor: 'nestjs-di', renderer: 'dependency-injection', inputs: {}}},
  repository: {
    root: fixture,
    mode: 'materialized',
    revision: {kind: 'commit', commit: 'fixture', ref: 'HEAD', dirty: false},
  },
  capabilities: {trusted: true, network: false},
} as const

const context = (trusted = true, inputs: Record<string, string> = {}): ExtractorContext => {
  const input = structuredClone(request)
  return {
    extractor: 'nestjs-di',
    files,
    toolchain: {checkout},
    input: {
      ...input,
      projection: {...input.projection, definition: {...input.projection.definition, inputs}},
      capabilities: {...input.capabilities, trusted},
    },
  }
}

const extractWith = async (passes: Passes<Analysis>) => run(await analyze(context()), passes)

test('the shop convention adds its queues and keeps every item of the built-in', async () => {
  const {builtIn, extraction, added} = await compose({
    builtIn: () => extractWith(defaults()),
    extend: () => extractWith(withQueues({})),
  })
  assert.deepEqual(
    builtIn.entities.filter(item => item.kind === 'service').map(item => item.id),
    [
      'service:OrdersModule:class:OrdersService',
      'service:OrdersModule:class:OrdersWorker',
      'service:OrdersModule:class:RefundsWorker',
      'service:OrdersModule:string:SHOP_NAME',
    ],
  )
  assert.ok(builtIn.relationships.some(item => item.kind === 'dependsOn'))
  assert.deepEqual(added, [
    'consumes:service:OrdersModule:class:OrdersWorker->queue:orders',
    'consumes:service:OrdersModule:class:RefundsWorker->queue:refunds',
    'queue:orders',
    'queue:refunds',
  ])
  assert.deepEqual(
    extraction.entities.find(item => item.id === 'queue:orders'),
    {id: 'queue:orders', kind: 'queue', label: 'orders', data: {name: 'orders'}},
  )
  assert.deepEqual(extraction.metadata, builtIn.metadata)
})

test('the default composition names its passes, and extensions keep to their own namespaces', async () => {
  assert.deepEqual(
    defaults().passes.map(pass => pass.name),
    [PASS_MODULES, PASS_REGISTRATIONS, PASS_DEPENDENCIES],
  )
  const claims = defaults().after(PASS_MODULES, {
    name: 'claims',
    run(flow) {
      flow.graph.draw({id: 'module:OrdersModule', kind: 'module', label: 'OrdersModule'})
    },
  })
  await assert.rejects(extractWith(claims), (error: unknown) => {
    assert.ok(error instanceof Error && error.cause instanceof RangeError)
    assert.match(error.cause.message, /reserved/u)
    return true
  })
  assert.throws(() => withQueues({}).after(PASS_DEPENDENCIES, queues), /unique/u)
})

test('loading the application needs a trusted run, checked before its inputs', async () => {
  await assert.rejects(analyze(context(false)), /pass --trust/u)
  await assert.rejects(analyze(context(false, {include: 'some'})), /pass --trust/u)
  await assert.rejects(extract(context(false, {include: 'some'})), /pass --trust/u)
  await assert.rejects(extract(context(true, {include: 'some'})), /inputs\.include must be "application" or "all"/u)
})

test("extract runs the passes while the application is loaded, in the project's directory", async () => {
  const seen: string[] = []
  await extract(context(), options =>
    defaults(options).after(PASS_MODULES, {
      name: 'directory',
      run() {
        seen.push(process.cwd())
      },
    }),
  )
  assert.deepEqual(seen, [realpathSync(fixture)])
  assert.notEqual(process.cwd(), realpathSync(fixture))
})

test('analyze reads the root module its options name', async () => {
  const analysis = await analyze(context(), {module: 'src/orders/orders.module.ts#OrdersModule'})
  assert.equal(analysis.rootModule, 'OrdersModule')
  assert.equal(analysis.entry, undefined)
  assert.equal((await analyze(context())).entry, 'src/main.ts')
})

// The runner's preload for an extractor it runs with `node`, which maps `@githubnext/projections-sdk/extractor` to its own.
const preload = fileURLToPath(new URL('../../cli/node/register.cjs', import.meta.url))
const queuesModule = JSON.stringify(new URL('nestjs-di/queues.ts', import.meta.url).href)

/** Run `script` as a custom extractor with `node`, as the runner does: the request on stdin, the preload loaded. */
function runExtractor(script: string, inputs: Record<string, string> = {}) {
  const definition = {...request.projection.definition, inputs}
  const input = {...request, projection: {...request.projection, definition}, repository: {...request.repository, checkout}}
  const ran = spawnSync(process.execPath, ['--require', preload, '--input-type=module', '--eval', script], {
    cwd: fixture,
    input: JSON.stringify(input),
    encoding: 'utf8',
  })
  const output: unknown = ran.stdout ? JSON.parse(ran.stdout) : undefined
  assert.ok(typeof output === 'object' && output !== null, ran.stderr)
  return {status: ran.status, stderr: ran.stderr, output}
}

/** The IDs of an extraction's entities. */
const entityIds = (output: object): unknown[] =>
  'entities' in output && Array.isArray(output.entities) ? output.entities.map((item: {id?: unknown}) => item.id) : []

test("main runs the extension as a custom extractor, declaring the built-in's vocabulary and presence", () => {
  const {status, stderr, output} = runExtractor(`import {main} from '@githubnext/projections-sdk/extractors/nestjs-di'
import {withQueues} from ${queuesModule}
await main(withQueues)`)
  assert.equal(status, 0, stderr)
  assert.ok('schema' in output && output.schema === 'architecture/v0')
  assert.ok(entityIds(output).includes('queue:orders'))
  assert.ok(entityIds(output).includes('service:OrdersModule:class:OrdersService'))
  assert.ok('vocabularies' in output && 'presence' in output)
  assert.deepEqual(output.vocabularies, ['dependency-injection/v0'])
  assert.equal(output.presence, 'present')
})

test('main reports a declared root module absent from the revision without loading the application', () => {
  const {status, stderr, output} = runExtractor(
    `import {main} from '@githubnext/projections-sdk/extractors/nestjs-di'
await main(() => { throw new Error('An absent application must not compose passes') })`,
    {module: 'src/missing.module.ts#MissingModule', tsconfig: 'tsconfig.json'},
  )
  assert.equal(status, 0, stderr)
  assert.deepEqual(output, {
    protocolVersion: 0,
    schema: 'architecture/v0',
    entities: [],
    relationships: [],
    vocabularies: ['dependency-injection/v0'],
    missingInputs: ['src/missing.module.ts'],
    presence: 'absent',
  })
})

test('main reports invalid configuration, and a snapshot only the built-in reads, as failure reports', () => {
  for (const inputs of [{include: 'some'}, {snapshot: 'nestjs.json'}]) {
    const {status, output} = runExtractor(
      `import {main} from '@githubnext/projections-sdk/extractors/nestjs-di'
await main()`,
      inputs,
    )
    assert.equal(status, 1)
    assert.ok('failure' in output && typeof output.failure === 'object' && output.failure !== null && 'summary' in output.failure)
    assert.match(String(output.failure.summary), /inputs\.(include|snapshot)/u)
  }
})
