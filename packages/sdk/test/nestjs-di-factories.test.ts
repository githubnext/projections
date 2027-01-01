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
  dependencies,
  type ExtractorContext,
  modules,
  NESTJS_DI,
  type Options,
  options,
  registrations,
  withAnalysis,
  withOptions,
} from '@githubnext/projections-sdk/extractors/nestjs-di'

const fixture = fileURLToPath(new URL('fixtures/nestjs-shop/', import.meta.url))
// The repository's root, where the workspace installs `typescript` and NestJS, as a project's checkout would.
const checkout = realpathSync(fileURLToPath(new URL('../../../', import.meta.url)))

/** A definition's inputs. */
type Inputs = NonNullable<Definition['inputs']>

const definition = (inputs: Inputs): Definition => ({id: 'services', extractor: 'nestjs-di', renderer: 'dependency-injection', inputs})

const context = (inputs: Inputs, {trusted = true, at = checkout} = {}): ExtractorContext => ({
  extractor: 'nestjs-di',
  files: ['package.json', 'tsconfig.json', 'src/main.ts', 'src/app.module.ts'],
  toolchain: {checkout: at},
  input: {
    protocolVersion: 0,
    projection: {id: 'services', definition: definition(inputs)},
    repository: {root: fixture, mode: 'materialized', revision: {kind: 'commit', commit: 'fixture', ref: 'HEAD', dirty: false}},
    capabilities: {trusted, network: false},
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

/** Options given as a caller without types might give them. */
const loose = (value: object): Options => ({...value})

/** Each invalid input, with the options that give it by hand. */
const invalid: [Inputs, Options][] = [
  [{include: 'bogus'}, loose({include: 'bogus'})],
  [{include: ''}, loose({include: ''})],
  [{module: ''}, {module: ''}],
  [{module: ' '}, {module: ' '}],
  [{entry: ''}, {entry: ''}],
  [{tsconfig: ''}, {tsconfig: ''}],
  [{tsconfig: ' '}, {tsconfig: ' '}],
]

test('each stage is made by its factory, and the default composition is made of them', () => {
  assert.deepEqual(
    [modules(), registrations(), dependencies()].map(stage => stage.name),
    [NESTJS_DI.MODULES, NESTJS_DI.REGISTRATIONS, NESTJS_DI.DEPENDENCIES],
  )
  assert.deepEqual(
    defaults(options(definition({}))).stages.map(stage => stage.name),
    [NESTJS_DI.MODULES, NESTJS_DI.REGISTRATIONS, NESTJS_DI.DEPENDENCIES],
  )
})

test("options reads the definition's inputs, the entry only without a root module", () => {
  assert.deepEqual(options(definition({})), {include: 'application'})
  assert.deepEqual(options(definition({include: 'all', entry: 'src/main.ts', tsconfig: 'tsconfig.json'})), {
    include: 'all',
    entry: 'src/main.ts',
    tsconfig: 'tsconfig.json',
  })
  assert.deepEqual(options(definition({module: 'src/app.module.ts#AppModule', entry: 3})), {
    include: 'application',
    module: 'src/app.module.ts#AppModule',
  })
})

test('the options given by hand are checked as their inputs are', async () => {
  for (const [inputs, given] of invalid) {
    const input = await thrown(() => options(definition(inputs)))
    assert.equal(await thrown(() => checkOptions(given)), input, JSON.stringify(inputs))
  }
})

test('withAnalysis rejects options its inputs would reject before it loads the application, in any run', async t => {
  // A checkout without `typescript` or NestJS: anything read past the check fails differently.
  const empty = await mkdtemp(path.join(tmpdir(), 'nestjs-di-'))
  t.after(() => rm(empty, {recursive: true, force: true}))
  for (const [inputs, given] of invalid) {
    const input = await thrown(() => options(definition(inputs)))
    assert.equal(await thrown(() => withAnalysis(context({}, {at: empty}), given, () => undefined)), input, JSON.stringify(inputs))
    assert.equal(await thrown(() => analyze(context({}, {at: empty}), given)), input, JSON.stringify(inputs))
  }
  const untrusted = await thrown(() => analyze(context({}, {trusted: false, at: empty}), loose({include: 'bogus'})))
  assert.equal(untrusted, await thrown(() => options(definition({include: 'bogus'}))))
})

test("withOptions gives the request the options name, and the definition's own options give it as it is", () => {
  const given = context({include: 'all', module: 'src/app.module.ts#AppModule', other: 1})
  assert.equal(withOptions(given, options(given.input.projection.definition)), given)
  assert.deepEqual(withOptions(given, {include: 'application', tsconfig: 'tsconfig.json'}).input.projection.definition.inputs, {
    include: 'application',
    other: 1,
    tsconfig: 'tsconfig.json',
  })
})
