// The Prisma 5–7 reader against the built-in prisma-schema's golden extractions: each fixture read by the project's
// own Prisma (here, the workspace's installed Prisma 6.19.3) gives the built-in's items, with the same IDs, data and
// evidence lines.
import assert from 'node:assert/strict'
import {mkdtemp, mkdir, readFile, rm, writeFile} from 'node:fs/promises'
import {tmpdir} from 'node:os'
import path from 'node:path'
import test from 'node:test'
import {fileURLToPath} from 'node:url'
import {fixtureRequest, type FixtureOptions} from '@githubnext/projections-sdk/extractor/testing'
import {
  columnId,
  extractSchema,
  read,
  scan,
  schemaDefaults,
  schemaFiles,
  schemaOptions,
  schemaRequest,
  PRISMA,
  tableId,
  type SchemaStage,
} from '../src/schema/index.ts'

/** The package directory, where the workspace's `prisma` resolves from, as a project's checkout would. */
const checkout = fileURLToPath(new URL('..', import.meta.url))
const fixtures = fileURLToPath(new URL('../../../extractors/prisma-schema/tests/fixtures/', import.meta.url))
const goldens = path.join(fixtures, 'goldens')

/** A definition's inputs, as a fixture's request carries them. */
type Inputs = NonNullable<FixtureOptions['inputs']>

/** The fixtures prisma-schema's output test pins as JSON, with the inputs it gives each. */
const cases: [string, Inputs][] = [
  ['schema', {schema: 'schema.prisma'}],
  ...['composite', 'compound', 'defaults', 'mysql-options', 'relations', 'self-relations', 'sqlserver-options', 'views'].map(
    (name): [string, Inputs] => [name, {schema: `cases/${name}.prisma`}],
  ),
  ...['mysql', 'postgresql', 'sqlserver'].map((name): [string, Inputs] => [`providers-${name}`, {schema: `providers/${name}.prisma`}]),
  ['folder', {schema: 'cases/folder'}],
  ['folder-listed', {schemas: ['cases/folder/', 'cases/folder/post.prisma']}],
]

/** JSON text with object keys sorted, as the goldens are written. */
function sorted(value: unknown): unknown {
  if (Array.isArray(value)) return value.map(sorted)
  if (typeof value !== 'object' || value === null) return value
  return Object.fromEntries(
    Object.entries(value)
      .toSorted(([left], [right]) => (left < right ? -1 : 1))
      .map(([key, item]) => [key, sorted(item)]),
  )
}

function byId(items: unknown): unknown[] {
  assert.ok(Array.isArray(items))
  const id = (item: unknown): string => String(typeof item === 'object' && item !== null ? Reflect.get(item, 'id') : '')
  return items.toSorted((left, right) => (id(left) < id(right) ? -1 : 1))
}

/** A saved extraction's items, in ID order (the runner's), as JSON text with sorted keys. */
function itemsOf(value: unknown): string {
  assert.ok(typeof value === 'object' && value !== null)
  return JSON.stringify(sorted([byId(Reflect.get(value, 'entities')), byId(Reflect.get(value, 'relationships'))]), null, 1)
}

test("every fixture gives the built-in prisma-schema's items, with the same IDs, data and evidence lines", async () => {
  for (const [name, inputs] of cases) {
    const extraction = await extractSchema({...schemaRequest(fixtureRequest(fixtures, {inputs})), checkout})
    const golden: unknown = JSON.parse(await readFile(path.join(goldens, `${name}.json`), 'utf8'))
    assert.equal(itemsOf(extraction), itemsOf(golden), name)
  }
})

test('a revision without schema files is absent', async () => {
  const extraction = await extractSchema({root: fixtures, files: ['README.md'], inputs: {}, checkout})
  assert.equal(extraction.presence, 'absent')
  assert.deepEqual(extraction.missingInputs, ['**/*.prisma'])
})

test("without the project's Prisma, the reader says what to install and installs nothing", async () => {
  const root = await mkdtemp(path.join(tmpdir(), 'prisma-schema-'))
  try {
    await writeFile(path.join(root, 'schema.prisma'), 'model A {\n  id Int @id\n}\n')
    await assert.rejects(
      extractSchema({root, files: ['schema.prisma'], inputs: {}}),
      /project's own Prisma CLI \(5\.x, 6\.x or 7\.x\), which isn't installed in .*Projections installs nothing/su,
    )
  } finally {
    await rm(root, {recursive: true, force: true})
  }
})

test("an invalid schema fails with Prisma's own message", async () => {
  const root = await mkdtemp(path.join(tmpdir(), 'prisma-schema-'))
  try {
    await mkdir(path.join(root, 'prisma'))
    await writeFile(path.join(root, 'prisma/schema.prisma'), 'model A {\n  id Int\n}\n')
    await assert.rejects(
      extractSchema({root, files: ['prisma/schema.prisma'], inputs: {}, checkout}),
      /Invalid Prisma schema \(prisma 6\.19\.3\): .*unique criteria/su,
    )
  } finally {
    await rm(root, {recursive: true, force: true})
  }
})

// A team's convention, as prisma-schema's README writes it in Rust: `/// @pii` above a field marks its column.
const pii: SchemaStage = {
  name: 'team/pii',
  run(context) {
    const {analysis} = context
    for (const model of analysis.datamodel.models) {
      for (const field of model.fields) {
        if (!field.documentation?.split('\n').some(line => line.trim() === '@pii')) continue
        const id = `pii:${columnId(analysis, model, field.name)}`
        context.graph.draw({id, kind: 'pii', label: `${model.name}.${field.name}`, data: {table: tableId(analysis, model)}})
        context.graph.connect({kind: 'marks', from: id, to: columnId(analysis, model, field.name)})
      }
    }
  },
}

test("a team's stage reads documentation comments and keeps every item of the default build", async () => {
  const root = fileURLToPath(new URL('fixtures/documented', import.meta.url))
  const request = {root, files: ['prisma/schema.prisma'], inputs: {}, checkout}
  const built = await extractSchema(request)
  const extended = await extractSchema(request, () => schemaDefaults().after(PRISMA.TABLES, pii))
  const ids = (items: readonly {id: string}[]) => items.map(item => item.id)
  const all = new Set([...ids(extended.entities), ...ids(extended.relationships)])
  assert.ok([...ids(built.entities), ...ids(built.relationships)].every(id => all.has(id)))
  assert.deepEqual(
    [...all].filter(id => id.startsWith('pii:') || id.startsWith('marks:')),
    ['pii:column:table%3A%2FCustomer/email', 'marks:pii:column:table%3A%2FCustomer/email->column:table%3A%2FCustomer/email'],
  )
})

test('the project root selects every schema file, and reading none needs no Prisma', () => {
  const files = ['prisma/schema.prisma', 'other.prisma', 'README.md']
  assert.deepEqual(schemaFiles({root: '.', files, inputs: {schema: '.'}}).files, ['other.prisma', 'prisma/schema.prisma'])
  // No checkout with Prisma installed: the reader returns before it loads one.
  assert.equal(read({root: tmpdir(), files: ['README.md'], inputs: {}}), undefined)
})

test("inputs are parsed once against the reader's options, naming each problem", () => {
  const options = (inputs: Record<string, unknown>) => () => schemaOptions({root: '.', files: [], inputs})
  assert.deepEqual(options({schemas: ['a.prisma', 'b']})(), {schemas: ['a.prisma', 'b']})
  assert.throws(options({schemas: []}), /inputs\.schemas must/u)
  assert.throws(options({conventions: {}}), /inputs\.conventions isn't an option of this extractor/u)
})

test('two one-to-many relations that share a name are not a many-to-many relation', async () => {
  const root = await mkdtemp(path.join(tmpdir(), 'prisma-schema-'))
  try {
    const schema = [
      'datasource db {\n  provider = "sqlite"\n  url      = "file:dev.db"\n}',
      'model A {\n  id Int @id\n  bs B[] @relation("Shared")\n}',
      'model B {\n  id  Int @id\n  aId Int\n  a   A   @relation("Shared", fields: [aId], references: [id])\n  cs  C[] @relation("Shared")\n}',
      'model C {\n  id  Int @id\n  bId Int\n  b   B   @relation("Shared", fields: [bId], references: [id])\n}',
    ].join('\n\n')
    await writeFile(path.join(root, 'schema.prisma'), `${schema}\n`)
    const extraction = await extractSchema({root, files: ['schema.prisma'], inputs: {}, checkout})
    assert.deepEqual(
      extraction.relationships.filter(item => item.kind === 'many-to-many'),
      [],
    )
    assert.equal(extraction.relationships.filter(item => item.kind === 'references').length, 2)
  } finally {
    await rm(root, {recursive: true, force: true})
  }
})

test('the scanner reads native types outside string literals, under any datasource name', () => {
  const field = (line: string) =>
    scan([['schema.prisma', `model A {\n${line}\n}\n`]])
      .blocks.get('model:A')
      ?.fields.get('text')
  assert.deepEqual(field('  text String @default("@db.VarChar(42)") @db.Text')?.nativeType, ['Text', []])
  assert.deepEqual(field('  text String @primary.VarChar(200)')?.nativeType, ['VarChar', ['200']])
  assert.equal(field('  text String @default("onUpdate: Cascade")')?.onUpdate, undefined)
})
