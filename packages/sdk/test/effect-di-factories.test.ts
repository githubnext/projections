import assert from 'node:assert/strict'
import {realpathSync} from 'node:fs'
import {mkdtemp, rm} from 'node:fs/promises'
import {tmpdir} from 'node:os'
import path from 'node:path'
import test from 'node:test'
import {fileURLToPath} from 'node:url'
import {
  analyze,
  checkOptions,
  type Definition,
  defaults,
  EFFECT_DI,
  type ExtractorContext,
  layers,
  options,
  provisions,
  services,
  withOptions,
} from '@githubnext/projections-sdk/extractors/effect-di'

const fixture = fileURLToPath(new URL('fixtures/effect-shop/', import.meta.url))
// The repository's root, where the workspace installs `typescript` and `effect`, as a project's checkout would.
const checkout = realpathSync(fileURLToPath(new URL('../../../', import.meta.url)))

/** A definition's inputs. */
type Inputs = NonNullable<Definition['inputs']>

const definition = (inputs: Inputs): Definition => ({id: 'services', extractor: 'effect-di', renderer: 'dependency-injection', inputs})

const context = (inputs: Inputs, at = checkout): ExtractorContext => ({
  extractor: 'effect-di',
  files: ['shop.ts', 'tsconfig.json'],
  toolchain: {checkout: at},
  input: {
    protocolVersion: 0,
    projection: {id: 'services', definition: definition(inputs)},
    repository: {root: fixture, mode: 'materialized', revision: {kind: 'commit', commit: 'fixture', ref: 'HEAD', dirty: false}},
    capabilities: {trusted: false, network: false},
  },
})

/** What `body` throws, as its message, or that it throws nothing. */
const thrown = async (body: () => unknown): Promise<string> => {
  let message = 'nothing thrown'
  try {
    await body()
  } catch (error) {
    message = error instanceof Error ? error.message : String(error)
  }
  return message
}

test('each stage is made by its factory, and the default composition is made of them', () => {
  assert.deepEqual(
    [services(), provisions(), layers()].map(stage => stage.name),
    [EFFECT_DI.SERVICES, EFFECT_DI.PROVISIONS, EFFECT_DI.LAYERS],
  )
  assert.deepEqual(
    defaults(options(definition({}))).stages.map(stage => stage.name),
    [EFFECT_DI.SERVICES, EFFECT_DI.PROVISIONS, EFFECT_DI.LAYERS],
  )
})

test("options reads the definition's tsconfig, and rejects one the project's reader would", async () => {
  assert.deepEqual(options(definition({})), {})
  assert.deepEqual(options(definition({tsconfig: 'tsconfig.json'})), {tsconfig: 'tsconfig.json'})
  for (const tsconfig of ['', ' ', 3, null, ['tsconfig.json']]) {
    const input = await thrown(() => options(definition({tsconfig})))
    assert.match(input, /\x60inputs\.tsconfig\x60 must be a nonempty array of nonempty strings/u, String(tsconfig))
  }
  for (const tsconfig of ['', ' ']) {
    assert.equal(await thrown(() => checkOptions({tsconfig})), await thrown(() => options(definition({tsconfig}))))
  }
})

test('analyze rejects options its inputs would reject before it loads the project', async t => {
  // A checkout without `typescript`: anything read past the check fails differently.
  const empty = await mkdtemp(path.join(tmpdir(), 'effect-di-'))
  t.after(() => rm(empty, {recursive: true, force: true}))
  for (const tsconfig of ['', ' ']) {
    const input = await thrown(() => options(definition({tsconfig})))
    assert.equal(await thrown(() => analyze(context({}, empty), {tsconfig})), input, tsconfig)
  }
  assert.notEqual(await thrown(() => analyze(context({}, empty), {tsconfig: 'tsconfig.json'})), '')
})

test("withOptions gives the request the options name, and the definition's own options give it as it is", () => {
  const given = context({tsconfig: 'tsconfig.json', other: 1})
  assert.equal(withOptions(given, options(given.input.projection.definition)), given)
  assert.deepEqual(withOptions(given, {tsconfig: 'other.json'}).input.projection.definition.inputs, {other: 1, tsconfig: 'other.json'})
  assert.deepEqual(withOptions(given, {}).input.projection.definition.inputs, {other: 1})
})

test('analyze reads the configuration its options name, as the definition naming it does', async () => {
  const named = await analyze(context({}), {tsconfig: 'tsconfig.json'})
  const declared = await analyze(context({tsconfig: 'tsconfig.json'}))
  assert.deepEqual(
    named.tags.map(tag => tag.key),
    declared.tags.map(tag => tag.key),
  )
})
