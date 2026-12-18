// The Prisma 5–7 reader against the built-in prisma-schema's golden extractions: each fixture read by the project's
// own Prisma (here, the workspace's installed Prisma 6.19.3) gives the built-in's items, with the same IDs, data and
// evidence lines.
import assert from 'node:assert/strict'
import {mkdtemp, mkdir, readdir, readFile, rm, stat, writeFile} from 'node:fs/promises'
import {tmpdir} from 'node:os'
import path from 'node:path'
import test from 'node:test'
import {fileURLToPath} from 'node:url'
import {extractSchema, PASS_TABLES, schemaDefaults, tableId, columnId, type SchemaPass} from '../src/schema/index.ts'

/** The package directory, where the workspace's `prisma` resolves from, as a project's checkout would. */
const checkout = fileURLToPath(new URL('..', import.meta.url))
const fixtures = fileURLToPath(new URL('../../../extractors/prisma-schema/tests/fixtures/', import.meta.url))
const goldens = path.join(fixtures, 'goldens')

async function walk(root: string, directory = ''): Promise<string[]> {
  const names = await readdir(path.join(root, directory))
  const files = await Promise.all(
    names.map(async name => {
      const relative = directory ? `${directory}/${name}` : name
      return (await stat(path.join(root, relative))).isDirectory() ? walk(root, relative) : [relative]
    }),
  )
  return files.flat().filter(file => !file.startsWith('goldens/') && !file.startsWith('expected/'))
}

/** The fixtures prisma-schema's output test pins as JSON, with the inputs it gives each. */
const cases: [string, Record<string, unknown>][] = [
  ['schema', {schema: 'schema.prisma'}],
  ...['composite', 'compound', 'defaults', 'mysql-options', 'relations', 'self-relations', 'sqlserver-options', 'views'].map(
    (name): [string, Record<string, unknown>] => [name, {schema: `cases/${name}.prisma`}],
  ),
  ...['mysql', 'postgresql', 'sqlserver'].map((name): [string, Record<string, unknown>] => [
    `providers-${name}`,
    {schema: `providers/${name}.prisma`},
  ]),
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
  const files = await walk(fixtures)
  for (const [name, inputs] of cases) {
    const extraction = await extractSchema({root: fixtures, files, inputs, checkout})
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
const pii: SchemaPass = {
  name: 'pii',
  run(flow) {
    const {analysis} = flow
    for (const model of analysis.datamodel.models) {
      for (const field of model.fields) {
        if (!field.documentation?.split('\n').some(line => line.trim() === '@pii')) continue
        const id = `pii:${columnId(analysis, model, field.name)}`
        flow.graph.draw({id, kind: 'pii', label: `${model.name}.${field.name}`, data: {table: tableId(analysis, model)}})
        flow.graph.connect({kind: 'marks', from: id, to: columnId(analysis, model, field.name)})
      }
    }
  },
}

test("a team's pass reads documentation comments and keeps every item of the default build", async () => {
  const root = path.join(fixtures, '..', '..', '..', '..', 'extensions', 'prisma', 'test', 'fixtures', 'documented')
  const context = {root, files: ['prisma/schema.prisma'], inputs: {}, checkout}
  const built = await extractSchema(context)
  const extended = await extractSchema(context, () => schemaDefaults().after(PASS_TABLES, pii))
  const ids = (items: readonly {id: string}[]) => items.map(item => item.id)
  const all = new Set([...ids(extended.entities), ...ids(extended.relationships)])
  assert.ok([...ids(built.entities), ...ids(built.relationships)].every(id => all.has(id)))
  assert.deepEqual(
    [...all].filter(id => id.startsWith('pii:') || id.startsWith('marks:')),
    ['pii:column:table%3A%2FCustomer/email', 'marks:pii:column:table%3A%2FCustomer/email->column:table%3A%2FCustomer/email'],
  )
})
