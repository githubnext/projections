// The factories and helpers work as their inputs do: they reject what the definition's inputs reject, and read the
// global prefix as `inputs.globalPrefix` is read.
import assert from 'node:assert/strict'
import {mkdirSync, mkdtempSync, rmSync, writeFileSync} from 'node:fs'
import {tmpdir} from 'node:os'
import path from 'node:path'
import {after, test} from 'node:test'
import {extraction} from '@githubnext/projections-sdk/extractor'
import {type FixtureOptions, fixtureRequest, isolated} from '@githubnext/projections-sdk/extractor/testing'
import {
  applications,
  controllersStage,
  defaults,
  entitiesStage,
  extract,
  files,
  globalPrefix,
  NESTJS_ROUTES,
  nestPackages,
  options,
  type Options,
  Pipeline,
  type Routing,
  RoutesFailure,
  routesStage,
  scanStage,
  select,
  valuesStage,
} from '@githubnext/projections-sdk/extractors/nestjs-routes'

const directories: string[] = []
after(() => {
  for (const directory of directories) rmSync(directory, {recursive: true, force: true})
})

/** A fresh directory holding `files`, removed after the tests. */
function written(contents: Readonly<Record<string, string>>): string {
  const root = mkdtempSync(path.join(tmpdir(), 'projections-nestjs-routes-'))
  directories.push(root)
  for (const [file, text] of Object.entries(contents)) {
    mkdirSync(path.dirname(path.join(root, file)), {recursive: true})
    writeFileSync(path.join(root, file), text)
  }
  return root
}

/** Drops a warning: these tests check extractions. */
function ignore(): void {
  // Nothing to keep.
}

/** The extraction `compose` makes of `root`, whose definition's inputs are `inputs`. */
const run = (root: string, compose: (given: Options) => Pipeline<Routing>, inputs: NonNullable<FixtureOptions['inputs']> = {}) =>
  isolated(async () => extraction(await extract(fixtureRequest(root, {id: 'routes', inputs}), compose, {warn: ignore})))

/** The built-in's stages, made by hand. */
function byHand(sources: readonly string[] | undefined, prefix: string | undefined): Pipeline<Routing> {
  return new Pipeline([
    files(sources),
    scanStage(),
    controllersStage(nestPackages()),
    valuesStage(),
    applications(prefix, nestPackages()),
    routesStage(),
    entitiesStage(),
  ])
}

/** What `body` throws, which must be a `RoutesFailure`. */
async function failure(body: () => unknown): Promise<RoutesFailure> {
  try {
    await body()
  } catch (error) {
    let cause: unknown = error
    while (cause instanceof Error && !(cause instanceof RoutesFailure)) cause = cause.cause
    assert.ok(cause instanceof RoutesFailure, String(error))
    return cause
  }
  throw new Error('nothing thrown')
}

const CONTROLLER =
  "import { Controller, Get } from '@nestjs/common';\n\n@Controller('orders')\nexport class OrdersController {\n  @Get()\n  list() {}\n}\n"

test('the files stage and select reject what inputs.sources rejects', async () => {
  const root = written({})
  for (const [given, inputs] of [
    [[], {sources: []}],
    [[''], {sources: ''}],
    [[' '], {sources: ' '}],
    [['src', 'a\0b'], {sources: ['src', 'a\0b']}],
  ] as const) {
    const input = await failure(() => options({inputs}))
    const stage = await failure(() => run(root, () => byHand(given, undefined)))
    assert.equal(stage.message, input.message, JSON.stringify(inputs))
    const helper = await failure(() => select(fixtureRequest(root), given))
    assert.equal(helper.message, input.message, JSON.stringify(inputs))
  }
  // Its summary is the built-in's own words; what's wrong with the input is its first error.
  const read = await failure(() => options({inputs: {sources: []}}))
  assert.equal(
    read.summary,
    'inputs.sources names nothing: name at least one file, folder or glob, or leave it out to find the controllers',
  )
  assert.deepEqual(read.first, {message: 'inputs.sources must name at least one file, folder or glob'})
})

test('the applications stage reads its prefix as inputs.globalPrefix is', async () => {
  const root = written({'src/orders.controller.ts': CONTROLLER})
  for (const prefix of ['api', '', '/']) {
    const builtIn = await run(root, () => defaults({globalPrefix: prefix}))
    assert.deepEqual(await run(root, () => byHand(undefined, prefix)), builtIn, JSON.stringify(prefix))
  }
  assert.equal(globalPrefix('//'), null)
  assert.equal(globalPrefix('api'), 'api')
  assert.equal(globalPrefix(undefined), undefined)
})

test("the files stage's selection decides presence as inputs.sources does", async () => {
  const root = written({'src/main.ts': 'export const port = 3000;\n'})
  const declared = await run(root, defaults, {sources: ['src']})
  assert.deepEqual(await run(root, () => defaults({sources: ['src']})), declared)
  // And a pipeline that discovers the files decides presence as a definition without sources does.
  const discovered = await run(root, () => defaults({}), {sources: ['src']})
  assert.deepEqual(discovered, await run(root, defaults))
})

test('a selection of ./ is the project, as . is', async () => {
  const root = written({'src/orders.controller.ts': CONTROLLER})
  const project = await run(root, defaults, {sources: '.'})
  assert.deepEqual(
    project.entities.map(entity => entity.id),
    ['route:/orders GET'],
  )
  assert.deepEqual(await run(root, defaults, {sources: './'}), project)
  assert.deepEqual(await run(root, defaults, {sources: ['./', 'src']}), project)
  // Slashes alone name no folder of the project: nothing is read, though the project is there.
  for (const sources of ['/', '//']) {
    const nothing = await run(root, defaults, {sources})
    assert.deepEqual(nothing.entities, [], sources)
    assert.equal(nothing.presence, 'present', sources)
  }
})

test('the controllers and applications stages read Nest from the packages they were made with', async () => {
  const root = written({
    'src/reports.controller.ts':
      "import { Controller, Get } from '../common/nest';\n\n@Controller('reports')\nexport class ReportsController {\n  @Get(':id')\n  show() {}\n}\n",
  })
  const packages = [...nestPackages(), '../common/nest']
  const routes = (extracted: Awaited<ReturnType<typeof run>>) =>
    extracted.entities.filter(entity => entity.kind === 'route').map(entity => entity.id)
  assert.deepEqual(routes(await run(root, defaults)), [])
  const made = new Pipeline<Routing>([
    files(),
    scanStage(),
    controllersStage(packages),
    valuesStage(),
    applications(undefined, packages),
    routesStage(),
    entitiesStage(),
  ])
  const byHandRoutes = routes(await run(root, () => made))
  assert.deepEqual(byHandRoutes, ['route:/reports/:id GET'])
  const replaced = await run(root, given =>
    defaults(given)
      .replace(NESTJS_ROUTES.CONTROLLERS, controllersStage(packages))
      .replace(NESTJS_ROUTES.APPLICATIONS, applications(given.globalPrefix, packages)),
  )
  assert.deepEqual(routes(replaced), byHandRoutes)
})
