// The drizzle-schema built-in's scenarios, as its Rust reader's tests had them, over the same fixtures and expected
// extractions: discovery and explicit inputs, absent revisions, custom SQL, and histories that can't be read.
import assert from 'node:assert/strict'
import {cp, mkdir, mkdtemp, readdir, readFile, rm, writeFile} from 'node:fs/promises'
import {tmpdir} from 'node:os'
import {join} from 'node:path'
import {test, type TestContext} from 'node:test'
import type {BuiltExtraction} from '@githubnext/projections-sdk/extractor'
import {fixtureRequest, isolated} from '@githubnext/projections-sdk/extractor/testing'
import {extract} from '../src/index.ts'
import {DrizzleError} from '../src/failure.ts'
import {isObject} from '../src/json.ts'
import {fixtures, revision} from './fixtures.ts'

async function project(t: TestContext) {
  const root = await mkdtemp(join(tmpdir(), 'drizzle-scenario-'))
  t.after(() => rm(root, {recursive: true, force: true}))
  return root
}

function run(root: string, inputs: Record<string, unknown> = {}) {
  return isolated(() => extract(fixtureRequest(root, {inputs})))
}

async function expected(name: string): Promise<unknown> {
  return JSON.parse(await readFile(join(fixtures, 'expected', name), 'utf8'))
}

function config(out: string) {
  return `import { defineConfig } from "drizzle-kit";\n\nexport default defineConfig({\n  dialect: "postgresql",\n  schema: "./src/db/schema.ts",\n  out: "${out}",\n});\n`
}

/** A fixture's extraction with its migrations moved from `drizzle` to `folder`. */
async function relocated(fixture: string, folder: string) {
  const extraction = await run(join(fixtures, 'library', fixture))
  const move = (path: string) => `${folder}/${path.slice('drizzle/'.length)}`
  const metadata = {...extraction.metadata, migrations: folder}
  if (Array.isArray(metadata.sources)) metadata.sources = metadata.sources.map(source => move(String(source)))
  const moved = <T extends {evidence?: {source: string}[] | undefined}>(item: T): T => ({
    ...item,
    evidence: item.evidence?.map(evidence => ({...evidence, source: move(evidence.source)})),
  })
  return {...extraction, metadata, entities: extraction.entities.map(moved), relationships: extraction.relationships.map(moved)}
}

/** An extraction without its source locations, migration names and row order, which differ between formats. */
function model({entities, relationships, metadata}: BuiltExtraction) {
  const items = (list: BuiltExtraction['entities']) =>
    list.map(({evidence: _source, ...item}) => item).toSorted((a, b) => a.id.localeCompare(b.id))
  const {sources: _sources, format: _format, latest: _latest, ...rest} = metadata ?? {}
  return {entities: items(entities), relationships: items(relationships), metadata: rest}
}

const fails = (summary: RegExp, detail: RegExp) => (error: unknown) =>
  error instanceof DrizzleError && summary.test(error.summary) && detail.test(error.message)

test('migrations are found in a monorepo, or where inputs.out or inputs.config name them', async t => {
  const root = await project(t)
  const api = 'apps/api/db/migrations'
  await cp(join(fixtures, 'library/postgresql/1.0/drizzle'), join(root, api), {recursive: true})
  await writeFile(join(root, 'apps/api/drizzle.config.ts'), config('./db/migrations'))
  await writeFile(join(root, 'package.json'), '{"private": true, "workspaces": ["apps/*"]}\n')
  const expectedApi = await relocated('postgresql/1.0', api)
  for (const inputs of [{}, {out: api}, {config: 'apps/api/drizzle.config.ts'}]) assert.deepEqual(await run(root, inputs), expectedApi)

  await cp(await revision(t, 'sqlite', '0.x', 2), join(root, 'apps/worker'), {recursive: true})
  await assert.rejects(run(root), fails(/several migration folders/u, /apps\/api\/db\/migrations, apps\/worker\/drizzle/u))
  const worker = await run(root, {config: 'apps/worker/drizzle.config.ts'})
  assert.deepEqual(worker, await relocated('sqlite/0.x', 'apps/worker/drizzle'))
})

test('a config is optional where migrations are found', async t => {
  const root = await revision(t, 'mysql', '0.x', 2)
  const withConfig = await run(root)
  assert.equal(withConfig.presence, 'present')
  await rm(join(root, 'drizzle.config.ts'))
  assert.deepEqual(await run(root), withConfig)
})

test('a revision without migrations is absent, naming what it looked for', async t => {
  const unborn = await project(t)
  await writeFile(join(unborn, 'drizzle.config.ts'), config('./drizzle'))
  const absent = await expected('no-migrations.json')
  for (const inputs of [{}, {config: 'drizzle.config.ts'}, {out: 'drizzle'}]) assert.deepEqual(await run(unborn, inputs), absent)
  const missing = await run(unborn, {config: 'other.config.ts'})
  assert.equal(missing.presence, 'absent')
  assert.deepEqual(missing.missingInputs, ['other.config.ts'])

  const empty = await project(t)
  assert.deepEqual(await run(empty), await expected('empty.json'))
  await assert.rejects(run(empty, {out: '../elsewhere'}), fails(/inside the project/u, /\.\.\/elsewhere is outside the project/u))
})

test('custom SQL changes the model only when a snapshot records it', async t => {
  const root = await project(t)
  const custom = 'drizzle/20990101000000_custom_sql'
  await writeFile(join(root, 'drizzle.config.ts'), config('./drizzle'))
  await mkdir(join(root, custom), {recursive: true})
  await writeFile(join(root, custom, 'migration.sql'), 'ALTER TABLE books ADD COLUMN notes text;')
  assert.equal((await run(root)).presence, 'absent')

  const base = await revision(t, 'postgresql', '1.0', 1)
  await cp(join(base, 'drizzle'), join(root, 'drizzle'), {recursive: true})
  const before = await run(root)
  assert.equal(before.presence, 'present')
  const source = before.metadata?.sources
  assert.ok(Array.isArray(source))
  const parent: unknown = JSON.parse(await readFile(join(root, String(source[0])), 'utf8'))
  assert.ok(isObject(parent))
  // drizzle-kit 1.0.0-rc.6 generate --custom writes a PostgreSQL diff with no deltas.
  const snapshot = {type: 'diff', version: '10', dialect: 'postgres', id: 'custom', prevIds: [parent.id], footprints: [], deltas: []}
  await writeFile(join(root, custom, 'snapshot.json'), JSON.stringify(snapshot))
  const after = await run(root)
  assert.equal(after.metadata?.latest, '20990101000000_custom_sql')
  assert.deepEqual(model(after), model(before))
})

test('1.0 migration folders are read over a leftover 0.x journal, with a warning', async t => {
  const root = await revision(t, 'postgresql', '1.0', 2)
  const alone = await run(root)
  await cp(join(fixtures, 'library/postgresql/0.x/drizzle/meta'), join(root, 'drizzle/meta'), {recursive: true})
  const messages: string[] = []
  t.mock.method(process.stderr, 'write', (message: string) => messages.push(message))
  assert.deepEqual(await run(root), alone)
  assert.equal(messages.join(''), await readFile(join(fixtures, 'expected/both-formats.diagnostics.txt'), 'utf8'))
})

test("a history that can't be read fails, naming the file", async t => {
  const missing = await revision(t, 'postgresql', '0.x', 2)
  await rm(join(missing, 'drizzle/meta/0001_snapshot.json'))
  await assert.rejects(run(missing), fails(/has no snapshot/u, /lists 0001_step_2, but its snapshot 0001_snapshot\.json is missing/u))

  const old = await revision(t, 'postgresql', '0.x', 1)
  const path = join(old, 'drizzle/meta/0000_snapshot.json')
  await writeFile(path, (await readFile(path, 'utf8')).replace('"version": "7"', '"version": "5"'))
  await assert.rejects(run(old), fails(/Use version 7/u, /0000_snapshot\.json has postgresql snapshot version 5/u))

  const broken = await revision(t, 'postgresql', '1.0', 3)
  const folders = (await readdir(join(broken, 'drizzle'))).toSorted()
  await rm(join(broken, 'drizzle', folders[1] ?? ''), {recursive: true})
  await assert.rejects(run(broken), fails(/parent migration is missing/u, /step_3\/snapshot\.json follows .*, which is missing/u))
})
