// The built-in prisma-schema (packages/extractors/prisma-schema/src/prisma.ts) as the Node helper runs it: this
// package's `extractProject` over the project, with `inputs.conventions` as its `tags()` stage. It is also the built-in's
// extension conformance test (docs/design/built-ins-from-public-parts.md): a team's convention composed on top of the
// default build, through the library, keeps every item the built-in draws.
import assert from 'node:assert/strict'
import {copyFile, mkdir, mkdtemp, readFile, rm, symlink, writeFile} from 'node:fs/promises'
import {tmpdir} from 'node:os'
import path from 'node:path'
import test from 'node:test'
import {fileURLToPath} from 'node:url'
import {fixtureRequest} from '@githubnext/projections-sdk/extractor/testing'
import {
  columnId,
  extractProject,
  isPrisma8,
  PRISMA,
  schemaDefaults,
  tableId,
  tags,
  type SchemaStage,
} from '@githubnext/projections-prisma/schema/library'
import {collectPrisma, collectPrismaRequest, conventionTags} from '../../prisma-schema/src/prisma.ts'

/** The workspace's root, a repository checkout with `prisma` installed, as a project's checkout would be. */
const checkout = fileURLToPath(new URL('../../../..', import.meta.url))
const fixtures = fileURLToPath(new URL('../../../extractors/prisma-schema/tests/fixtures/', import.meta.url))
const documented = fileURLToPath(new URL('fixtures/documented', import.meta.url))

const run = (root: string, files: readonly string[], inputs: Record<string, unknown> = {}) => ({
  root,
  files,
  inputs,
  checkout,
  trusted: false,
})

/** Items by ID, as JSON text with sorted keys. */
function items(extraction: {entities: readonly {id: string}[]; relationships: readonly {id: string}[]}): string {
  const sorted = (value: unknown): unknown => {
    if (Array.isArray(value)) return value.map(sorted)
    if (typeof value !== 'object' || value === null) return value
    return Object.fromEntries(
      Object.entries(value)
        .toSorted(([left], [right]) => (left < right ? -1 : 1))
        .map(([key, item]) => [key, sorted(item)]),
    )
  }
  const byId = <T extends {id: string}>(list: readonly T[]) => list.toSorted((left, right) => (left.id < right.id ? -1 : 1))
  return JSON.stringify(sorted([byId(extraction.entities), byId(extraction.relationships)]))
}

test("the built-in gives the golden extraction's items of every fixture prisma-schema pins", async () => {
  const files = fixtureRequest(fixtures).files()
  for (const [name, inputs] of [
    ['schema', {schema: 'schema.prisma'}],
    ['views', {schema: 'cases/views.prisma'}],
    ['folder', {schema: 'cases/folder'}],
    ['providers-postgresql', {schema: 'providers/postgresql.prisma'}],
  ] as const) {
    const built = await collectPrisma(run(fixtures, files, inputs))
    const golden: unknown = JSON.parse(await readFile(path.join(fixtures, 'goldens', `${name}.json`), 'utf8'))
    // eslint-disable-next-line @typescript-eslint/no-unsafe-type-assertion -- a saved database/v0 extraction
    assert.equal(items(built), items(golden as Parameters<typeof items>[0]), name)
  }
})

/** A team's convention: `/// @pii` above a field marks its column, as an item of its own linked to it. */
const pii: SchemaStage = {
  name: 'team/pii',
  run(context) {
    const {analysis} = context
    for (const model of analysis.datamodel.models) {
      for (const field of model.fields.filter(item => item.documentation?.includes('@pii'))) {
        const column = columnId(analysis, model, field.name)
        context.graph.draw({id: `pii:${column}`, kind: 'pii', label: field.name, data: {table: tableId(analysis, model)}})
        context.graph.connect({kind: 'marks', from: `pii:${column}`, to: column})
      }
    }
  },
}

test("a team's convention composes on the built-in's default build without changing it", async () => {
  const request = run(documented, ['prisma/schema.prisma'])
  const built = await collectPrisma(request)
  const extended = await extractProject(request, {}, {schema: options => schemaDefaults(options).after(PRISMA.TABLES, pii)})
  const kept = new Set([...extended.entities, ...extended.relationships].map(item => item.id))
  assert.ok([...built.entities, ...built.relationships].every(item => kept.has(item.id)))
  assert.ok(kept.has('pii:column:table%3A%2FCustomer/email'))
})

test('inputs.conventions draws the tags tags() draws, and nothing else changes', async () => {
  const conventions = {fields: {pii: {on: ['column'], tag: 'pii'}, owner: {on: ['table', 'view'], tag: 'audited'}}}
  assert.deepEqual(conventionTags({conventions}), {pii: {on: ['column'], tag: 'pii'}, owner: {on: ['table', 'view'], tag: 'audited'}})
  const request = run(documented, ['prisma/schema.prisma'], {conventions})
  const drawn = await collectPrisma(request)
  const composed = await extractProject(
    request,
    {},
    {
      schema: options => schemaDefaults(options).after(PRISMA.TABLES, tags(conventionTags({conventions}))),
    },
  )
  assert.equal(items(drawn), items(composed))
  assert.equal(drawn.entities.find(item => item.id === 'column:table%3A%2FCustomer/email')?.data?.pii, true)
  assert.equal(drawn.entities.find(item => item.id === 'table:/Order')?.data?.owner, true)
  // Without conventions, it is the default build.
  assert.equal(
    items(await collectPrisma(run(documented, ['prisma/schema.prisma'], {conventions: {}}))),
    items(await collectPrisma(run(documented, ['prisma/schema.prisma']))),
  )
})

test('inputs.schemas or inputs.schema, one path or a list, selects only those files, as the Rust side checks them', async () => {
  const root = await mkdtemp(path.join(tmpdir(), 'prisma-builtin-'))
  try {
    await writeFile(path.join(root, 'first.prisma'), 'model First {\n  id Int @id\n}\n')
    await writeFile(path.join(root, 'broken.prisma'), 'model Broken {\n')
    const files = ['broken.prisma', 'first.prisma']
    for (const inputs of [{schemas: 'first.prisma'}, {schema: ['first.prisma']}, {schemas: ['first.prisma'], schema: 'broken.prisma'}]) {
      const built = await collectPrisma(run(root, files, inputs))
      assert.deepEqual(
        built.entities.filter(entity => entity.kind === 'table').map(entity => entity.label),
        ['First'],
        JSON.stringify(inputs),
      )
    }
  } finally {
    await rm(root, {recursive: true, force: true})
  }
})

test("the runner's request is read within its scope: a schema outside it isn't read", async () => {
  const root = await mkdtemp(path.join(tmpdir(), 'prisma-builtin-'))
  try {
    await mkdir(path.join(root, 'a'))
    await mkdir(path.join(root, 'b'))
    await writeFile(path.join(root, 'a/schema.prisma'), 'model Inside {\n  id Int @id\n}\n')
    await writeFile(path.join(root, 'b/schema.prisma'), 'model Broken {\n')
    const request = fixtureRequest(root).toJSON()
    const built = await collectPrismaRequest({...request, repository: {...request.repository, scope: ['a']}}, checkout)
    assert.deepEqual(
      built.entities.filter(entity => entity.kind === 'table').map(entity => entity.label),
      ['Inside'],
    )
  } finally {
    await rm(root, {recursive: true, force: true})
  }
})

test("the runner's request is read through the SDK's reader: a schema behind a linked folder isn't read", async t => {
  const root = await mkdtemp(path.join(tmpdir(), 'prisma-builtin-'))
  const outside = await mkdtemp(path.join(tmpdir(), 'prisma-outside-'))
  try {
    await writeFile(path.join(outside, 'schema.prisma'), 'model Outside {\n  id Int @id\n}\n')
    try {
      await symlink(outside, path.join(root, 'prisma'), 'dir')
    } catch {
      t.skip('this file system makes no folder links')
      return
    }
    // The runner lists the revision's files; a listing that names the linked schema is still read only through no link.
    const listing = path.join(outside, 'files.json')
    await writeFile(listing, JSON.stringify(['prisma/schema.prisma']))
    const request = fixtureRequest(root, {inputs: {schema: 'prisma/schema.prisma'}}).toJSON()
    await assert.rejects(
      collectPrismaRequest({...request, repository: {...request.repository, files: {file: listing}}}, checkout),
      /may not traverse symlinks/u,
    )
  } finally {
    await rm(root, {recursive: true, force: true})
    await rm(outside, {recursive: true, force: true})
  }
})

test("a workspace's own Prisma, installed beside its schema, reads it from the repository's root", async () => {
  const root = await mkdtemp(path.join(tmpdir(), 'prisma-builtin-'))
  try {
    const installed = path.join(path.dirname(fileURLToPath(import.meta.resolve('prisma/package.json'))))
    for (const file of ['package.json', 'build/prisma_schema_build_bg.wasm']) {
      await mkdir(path.dirname(path.join(root, 'apps/api/node_modules/prisma', file)), {recursive: true})
      await copyFile(path.join(installed, file), path.join(root, 'apps/api/node_modules/prisma', file))
    }
    await mkdir(path.join(root, 'apps/api/prisma'), {recursive: true})
    await writeFile(path.join(root, 'apps/api/prisma/schema.prisma'), 'model Account {\n  id Int @id\n}\n')
    const built = await collectPrisma({
      ...run(root, ['apps/api/prisma/schema.prisma'], {schema: 'apps/api/prisma/schema.prisma'}),
      checkout: root,
    })
    assert.deepEqual(
      built.entities.filter(entity => entity.kind === 'table').map(entity => entity.label),
      ['Account'],
    )
  } finally {
    await rm(root, {recursive: true, force: true})
  }
})

test("a nested project's definition may name a schema file above it, read through the runner's request", async () => {
  const root = await mkdtemp(path.join(tmpdir(), 'prisma-builtin-'))
  try {
    const installed = path.dirname(fileURLToPath(import.meta.resolve('prisma/package.json')))
    for (const file of ['package.json', 'build/prisma_schema_build_bg.wasm']) {
      await mkdir(path.dirname(path.join(root, 'node_modules/prisma', file)), {recursive: true})
      await copyFile(path.join(installed, file), path.join(root, 'node_modules/prisma', file))
    }
    await mkdir(path.join(root, 'shared'))
    await mkdir(path.join(root, 'apps/api'), {recursive: true})
    await writeFile(path.join(root, 'shared/schema.prisma'), 'model Shared {\n  id Int @id\n}\n')
    await writeFile(path.join(root, 'apps/api/index.ts'), '')
    const listing = path.join(root, 'files.json')
    await writeFile(listing, JSON.stringify(['apps/api/index.ts', 'shared/schema.prisma']))
    const request = fixtureRequest(root, {inputs: {schema: '../../shared/schema.prisma'}}).toJSON()
    const nested = {...request, repository: {...request.repository, project: 'apps/api', files: {file: listing}}}
    const built = await collectPrismaRequest(nested, path.join(root, 'apps/api'), root)
    assert.deepEqual(
      built.entities.filter(entity => entity.kind === 'table').map(entity => entity.label),
      ['Shared'],
    )
    // Named, but not the revision's: a missing input, as the built-in reports one.
    const gone = {
      ...nested,
      projection: {
        ...nested.projection,
        definition: {...nested.projection.definition, inputs: {schemas: ['../../shared/schema.prisma', '../../gone/schema.prisma']}},
      },
    }
    assert.deepEqual((await collectPrismaRequest(gone, path.join(root, 'apps/api'), root)).missingInputs, ['../../gone/schema.prisma'])
    // A Prisma 8 schema above it is read from the contract beside it, which only the request lists.
    const contract = await readFile(new URL('fixtures/shop/prisma/contract.json', import.meta.url), 'utf8')
    await mkdir(path.join(root, 'next'))
    await writeFile(path.join(root, 'next/schema.prisma'), '// use prisma-8\n')
    await writeFile(path.join(root, 'next/schema.json'), contract)
    await writeFile(listing, JSON.stringify(['apps/api/index.ts', 'next/schema.json', 'next/schema.prisma', 'shared/schema.prisma']))
    const next = {
      ...nested,
      projection: {...nested.projection, definition: {...nested.projection.definition, inputs: {schema: '../../next/schema.prisma'}}},
    }
    const read = await collectPrismaRequest(next, path.join(root, 'apps/api'), root)
    assert.ok(
      read.entities.some(entity => entity.kind === 'table'),
      JSON.stringify(read),
    )
    assert.ok(JSON.stringify(read).includes('../../next/schema.json'), 'evidence names the contract above the project')
  } finally {
    await rm(root, {recursive: true, force: true})
  }
})

test('a Prisma 8 schema is read from the contract it commits, with no Prisma installed', async () => {
  const contract = await readFile(fileURLToPath(new URL('fixtures/qualified-indexes/prisma/contract.json', import.meta.url)), 'utf8')
  const root = await mkdtemp(path.join(tmpdir(), 'projections-prisma-builtin-'))
  try {
    await mkdir(path.join(root, 'prisma'), {recursive: true})
    await writeFile(path.join(root, 'prisma/contract.prisma'), '// use prisma-8\n')
    await writeFile(path.join(root, 'prisma/contract.json'), contract)
    const built = await collectPrisma({root, files: ['prisma/contract.json', 'prisma/contract.prisma'], inputs: {}, trusted: false})
    assert.deepEqual(built.metadata?.sources, ['prisma/contract.json'])
    assert.ok(built.entities.length > 0)
  } finally {
    await rm(root, {recursive: true, force: true})
  }
})

test("a Prisma 8 schema is marked as prisma-schema's Rust copy reads it (tests/prisma-8-markers.txt)", async () => {
  const text = await readFile(path.join(fixtures, '../prisma-8-markers.txt'), 'utf8')
  const cases = text.split('\n').filter(line => line !== '' && !line.startsWith('#'))
  assert.ok(cases.length > 10)
  for (const line of cases) {
    const [kind, source = ''] = line.split('\t')
    const parsed: unknown = JSON.parse(source)
    assert.equal(typeof parsed, 'string')
    assert.equal(isPrisma8(String(parsed)), kind === 'marked', source)
  }
})
