// The Prisma 5–7 reader against the built-in prisma-schema's golden extractions: each fixture read by the project's
// own Prisma (here, the workspace's installed Prisma 6.19.3) gives the built-in's items, with the same IDs, data and
// evidence lines.
import assert from 'node:assert/strict'
import {spawnSync} from 'node:child_process'
import {copyFile, mkdtemp, mkdir, readFile, rm, symlink, writeFile} from 'node:fs/promises'
import {tmpdir} from 'node:os'
import path from 'node:path'
import test from 'node:test'
import {fileURLToPath} from 'node:url'
import {fixtureRequest, type FixtureOptions} from '@githubnext/projections-sdk/extractor/testing'
import {
  annotate,
  columnId,
  documentationTags,
  extractProject,
  extractSchema,
  isPrisma8,
  loadEngine,
  locatePrisma,
  tags,
  read,
  scan,
  schemaDefaults,
  schemaFiles,
  schemaOptions,
  schemaRequest,
  PRISMA,
  PrismaFailure,
  tableId,
  type SchemaStage,
} from '../src/schema/index.ts'

/** The workspace's root, a repository checkout with `prisma` installed, as a project's checkout would be. */
const checkout = fileURLToPath(new URL('../../../..', import.meta.url))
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
    const extraction = await extractSchema({...schemaRequest(fixtureRequest(fixtures, {inputs})), checkout, checkoutRoot: checkout})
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

/** Installs the workspace's Prisma (its manifest and schema engine) in `directory`'s `node_modules`. */
async function installPrisma(directory: string): Promise<string> {
  const installed = path.join(checkout, 'node_modules/prisma')
  const to = path.join(directory, 'node_modules/prisma')
  for (const file of ['package.json', 'build/prisma_schema_build_bg.wasm']) {
    await mkdir(path.dirname(path.join(to, file)), {recursive: true})
    await copyFile(path.join(installed, file), path.join(to, file))
  }
  return to
}

test("the project's Prisma is found only within the checkout, never above it or through a link out of it", async t => {
  const outside = await mkdtemp(path.join(tmpdir(), 'prisma-outside-'))
  try {
    // Installed above the checkout: not looked for.
    await installPrisma(outside)
    const above = path.join(outside, 'repository')
    await mkdir(path.join(above, 'prisma'), {recursive: true})
    assert.throws(() => locatePrisma(path.join(above, 'prisma'), above), /isn't installed in .* or a folder above it in the checkout/u)
    // Found within it, from a folder below its install.
    await installPrisma(above)
    assert.equal(locatePrisma(path.join(above, 'prisma'), above).version, '6.19.3')
    // Linked from outside the checkout: refused, the package or its engine.
    const linked = await mkdtemp(path.join(tmpdir(), 'prisma-linked-'))
    t.after(() => rm(linked, {recursive: true, force: true}))
    await mkdir(path.join(linked, 'node_modules'))
    try {
      await symlink(path.join(outside, 'node_modules/prisma'), path.join(linked, 'node_modules/prisma'), 'dir')
    } catch {
      t.skip('this file system makes no folder links')
      return
    }
    assert.throws(() => locatePrisma(linked, linked), /resolved outside the repository checkout/u)
    const engine = await mkdtemp(path.join(tmpdir(), 'prisma-engine-'))
    t.after(() => rm(engine, {recursive: true, force: true}))
    const installed = await installPrisma(engine)
    await rm(path.join(installed, 'build/prisma_schema_build_bg.wasm'))
    await symlink(
      path.join(outside, 'node_modules/prisma/build/prisma_schema_build_bg.wasm'),
      path.join(installed, 'build/prisma_schema_build_bg.wasm'),
    )
    assert.throws(() => loadEngine(engine, engine), /Prisma schema engine resolved outside the repository checkout/u)
  } finally {
    await rm(outside, {recursive: true, force: true})
  }
})

test("an invalid schema fails in the package's words, located at Prisma's first error", async () => {
  const root = await mkdtemp(path.join(tmpdir(), 'prisma-schema-'))
  try {
    await mkdir(path.join(root, 'prisma'))
    await writeFile(path.join(root, 'prisma/schema.prisma'), 'model A {\n  id Int\n}\n')
    await assert.rejects(extractSchema({root, files: ['prisma/schema.prisma'], inputs: {}, checkout}), (error: unknown) => {
      assert.ok(error instanceof PrismaFailure)
      assert.equal(error.summary, "The project's prisma 6.19.3 rejects its schema: fix the first error it reports")
      assert.deepEqual({path: error.first?.path, line: error.first?.line}, {path: 'prisma/schema.prisma', line: 1})
      assert.match(String(error.first?.message), /unique criteria/u)
      assert.match(error.message, /First: prisma\/schema\.prisma:1: .*unique criteria/u)
      return true
    })
    await writeFile(path.join(root, 'prisma/schema.prisma'), 'model B {\n')
    await assert.rejects(extractSchema({root, files: ['prisma/schema.prisma'], inputs: {}, checkout}), (error: unknown) => {
      assert.ok(error instanceof PrismaFailure)
      const {first} = error
      assert.ok(first)
      assert.equal(first.path, 'prisma/schema.prisma')
      assert.match(first.message, /^This line is invalid/u)
      return true
    })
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

test('annotate keeps a __proto__ data key as data, not as the prototype', async () => {
  const root = await mkdtemp(path.join(tmpdir(), 'prisma-schema-'))
  try {
    await writeFile(path.join(root, 'schema.prisma'), 'model User {\n  id Int @id\n}\n')
    const proto: SchemaStage = {
      name: 'team/proto',
      run(context) {
        const [model] = context.analysis.datamodel.models
        if (model) annotate(context, tableId(context.analysis, model), '__proto__', {owner: 'payments'})
      },
    }
    const built = await extractSchema({root, files: ['schema.prisma'], inputs: {}, checkout, checkoutRoot: checkout}, options =>
      schemaDefaults(options).after(PRISMA.TABLES, proto),
    )
    const table = built.entities.find(entity => entity.kind === 'table')
    assert.ok(table?.data && Object.hasOwn(table.data, '__proto__'))
    assert.deepEqual(Object.getOwnPropertyDescriptor(table.data, '__proto__')?.value, {owner: 'payments'})
    assert.equal(Object.getPrototypeOf(table.data), Object.prototype)
  } finally {
    await rm(root, {recursive: true, force: true})
  }
})

test('a named path that goes into a folder and back out is the file it names', async () => {
  const root = await mkdtemp(path.join(tmpdir(), 'prisma-schema-'))
  try {
    await writeFile(path.join(root, 'schema.prisma'), 'model User {\n  id Int @id\n}\n')
    const built = await extractSchema({
      root,
      files: ['schema.prisma'],
      inputs: {schema: 'dir/../schema.prisma'},
      checkout,
      checkoutRoot: checkout,
    })
    assert.deepEqual(
      built.entities.filter(entity => entity.kind === 'table').map(entity => entity.label),
      ['User'],
    )
  } finally {
    await rm(root, {recursive: true, force: true})
  }
})

test('a named schema the revision lacks is a missing input beside the ones read', async () => {
  const root = await mkdtemp(path.join(tmpdir(), 'prisma-schema-'))
  try {
    await writeFile(path.join(root, 'first.prisma'), 'model First {\n  id Int @id\n}\n')
    const request = {root, files: ['first.prisma'], inputs: {}, checkout, checkoutRoot: checkout}
    const options = {schemas: ['first.prisma', 'removed.prisma']}
    for (const built of [await extractProject(request, options), await extractSchema({...request, inputs: options})]) {
      assert.deepEqual(built.missingInputs, ['removed.prisma'])
      assert.equal(built.entities.filter(entity => entity.kind === 'table').length, 1)
    }
  } finally {
    await rm(root, {recursive: true, force: true})
  }
})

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
  assert.deepEqual(schemaFiles({root: '.', files, inputs: {}}, {schema: '.'}).files, ['other.prisma', 'prisma/schema.prisma'])
  // No checkout with Prisma installed: the reader returns before it loads one.
  assert.equal(read({root: tmpdir(), files: ['README.md'], inputs: {}}, {}), undefined)
})

test("inputs are parsed once against the reader's options, naming each problem", () => {
  const options = (inputs: Record<string, unknown>) => () => schemaOptions({root: '.', files: [], inputs})
  assert.deepEqual(options({schemas: ['a.prisma', 'b']})(), {schemas: ['a.prisma', 'b']})
  assert.throws(options({schemas: []}), /inputs\.schemas must/u)
  assert.throws(options({conventions: {}}), /inputs\.conventions isn't an option of this extractor/u)
  assert.throws(options({schema: 'a.prisma', snapshot: 's.json'}), /inputs\.schema is an alternative to inputs\.snapshot/u)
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

test('tags() draws documentation tags as data on the items they document, and nothing else changes', async () => {
  const root = fileURLToPath(new URL('fixtures/documented', import.meta.url))
  const request = {root, files: ['prisma/schema.prisma'], inputs: {}, checkout}
  const built = await extractSchema(request)
  const tagged = await extractSchema(request, options =>
    schemaDefaults(options).after(
      PRISMA.TABLES,
      tags({pii: 'column', audited: ['table', 'view'], note: {on: 'column', tag: 'deprecated'}}),
    ),
  )
  const data = (extraction: typeof built, id: string) => extraction.entities.find(item => item.id === id)?.data
  assert.deepEqual(data(tagged, 'column:table%3A%2FCustomer/email'), {...data(built, 'column:table%3A%2FCustomer/email'), pii: true})
  assert.equal(data(tagged, 'table:/Customer')?.audited, true)
  assert.equal(data(tagged, 'table:/Order')?.audited, true)
  assert.equal(data(tagged, 'column:table%3A%2FOrder/created')?.note, 'use placedAt')
  assert.equal(data(tagged, 'column:table%3A%2FCustomer/address')?.pii, undefined)
  // Everything else is as the default build draws it.
  const strip = (extraction: typeof built) =>
    extraction.entities.map(({data: given, ...item}) => {
      const {pii: _pii, audited: _audited, note: _note, ...rest} = given ?? {}
      return {...item, data: rest}
    })
  assert.deepEqual(strip(tagged), strip(built))
  assert.deepEqual(tagged.relationships, built.relationships)
})

test('tags() rejects what a definition’s conventions reject, before it draws anything', () => {
  assert.throws(() => tags({type: 'column'}), /already draws data\.type on a column/u)
  assert.throws(() => tags({'1st': 'table'}), /a data key is a letter/u)
  assert.throws(() => tags({owner: {on: 'table', tag: '@owner'}}), /a tag's name is a letter/u)
  assert.throws(() => tags({owner: []}), /name the kinds it is drawn on/u)
  // @ts-expect-error -- a kind tags aren't drawn on
  assert.throws(() => tags({owner: 'index'}), /index isn't a kind tags are drawn on/u)
})

test('documentation tags: a line that starts with a tag is one, and a tag written twice keeps its first', () => {
  const found = documentationTags(
    [
      'A customer of the shop.',
      '@audited',
      '  @owner   payments team  ',
      '@owner billing',
      'Mail @pii, not a tag',
      '@ spaced',
      '@1st',
    ].join('\n'),
  )
  assert.deepEqual(
    [...found],
    [
      ['audited', ''],
      ['owner', 'payments team'],
    ],
  )
})

test('inputs.snapshot reads a pre-exported schema instead, and a revision without it is absent', async () => {
  const root = await mkdtemp(path.join(tmpdir(), 'projections-prisma-snapshot-'))
  try {
    const exported = await extractSchema({root: fixtures, files: ['schema.prisma'], inputs: {schema: 'schema.prisma'}, checkout})
    await writeFile(path.join(root, 'schema.json'), JSON.stringify(exported))
    const snapshot = await extractSchema({root, files: ['schema.json'], inputs: {snapshot: 'schema.json'}})
    assert.deepEqual(snapshot.entities, exported.entities)
    assert.deepEqual(snapshot.metadata, {...exported.metadata, authority: 'pre-exported database schema', snapshot: 'schema.json'})
    const missing = await extractSchema({root, files: [], inputs: {snapshot: 'exported/schema.json'}})
    assert.equal(missing.presence, 'absent')
    assert.deepEqual(missing.missingInputs, ['exported/schema.json'])
    await writeFile(path.join(root, 'bad.json'), JSON.stringify({...exported, entities: [{id: 'column:x', kind: 'column', data: {}}]}))
    await assert.rejects(
      extractSchema({root, files: ['bad.json'], inputs: {snapshot: 'bad.json'}}),
      /isn't a database extraction.*data\.type/su,
    )
  } finally {
    await rm(root, {recursive: true, force: true})
  }
})

test('extractProject reads Prisma 5–7 schemas with Prisma, and a Prisma 8 schema from the contract beside it', async () => {
  const schema = {...schemaRequest(fixtureRequest(fixtures, {inputs: {schema: 'schema.prisma'}})), checkout, checkoutRoot: checkout}
  assert.deepEqual(await extractProject(schema, {schema: 'schema.prisma'}), await extractSchema(schema))
  const contracts = fileURLToPath(new URL('fixtures/qualified-indexes/', import.meta.url))
  const contract = await readFile(path.join(contracts, 'prisma/contract.json'), 'utf8')
  const root = await mkdtemp(path.join(tmpdir(), 'projections-prisma-project-'))
  const write = async (file: string, text: string) => {
    await mkdir(path.dirname(path.join(root, file)), {recursive: true})
    await writeFile(path.join(root, file), text)
  }
  const run = (files: string[]) => extractProject({root, files, inputs: {}}, {})
  try {
    // A config's `output` puts it elsewhere: the revision's only contract.json, outside migration snapshots.
    await write('db/schema.prisma', '// use prisma-8\n')
    await write('generated/contract.json', contract)
    await write('migrations/snapshots/abc/contract.json', contract)
    const found = await run(['db/schema.prisma', 'generated/contract.json', 'migrations/snapshots/abc/contract.json'])
    assert.deepEqual(found.metadata?.sources, ['generated/contract.json'])
    // Two, neither beside it: it names the one it expects.
    await write('other/contract.json', contract)
    await assert.rejects(run(['db/schema.prisma', 'generated/contract.json', 'other/contract.json']), /db\/schema\.json, isn't committed/u)
    // Beside it, by Prisma's default: the schema's own name.
    await write('db/schema.json', contract)
    const beside = await run(['db/schema.prisma', 'db/schema.json', 'generated/contract.json', 'other/contract.json'])
    assert.deepEqual(beside.metadata?.sources, ['db/schema.json'])
    // A Prisma 7 schema read with it is another schema.
    await write('legacy/schema.prisma', 'model A {\n  id Int @id\n}\n')
    await assert.rejects(
      run(['db/schema.prisma', 'db/schema.json', 'legacy/schema.prisma']),
      /name the schema to read with inputs\.schema/u,
    )
    // Without schema files, the revision is absent; a snapshot is read instead of either.
    assert.equal((await run(['README.md'])).presence, 'absent')
  } finally {
    await rm(root, {recursive: true, force: true})
  }
})

test('a Prisma 8 schema is marked on its first line, as Prisma reads it', () => {
  for (const marked of ['// use prisma-8', '  //use   prisma-8\nmodel A {}', '\uFEFF// use prisma-next', '// use prisma-8 ']) {
    assert.ok(isPrisma8(marked), JSON.stringify(marked))
  }
  for (const unmarked of ['// use prisma-80', '/// use prisma-8', 'model A {}\n// use prisma-8', '// useprisma-8', '# use prisma-8']) {
    assert.ok(!isPrisma8(unmarked), JSON.stringify(unmarked))
  }
})

test("a tag's data key may be a name objects have, such as constructor", async () => {
  const root = fileURLToPath(new URL('fixtures/documented', import.meta.url))
  const request = {root, files: ['prisma/schema.prisma'], inputs: {}, checkout}
  const tagged = await extractSchema(request, options =>
    schemaDefaults(options).after(PRISMA.TABLES, tags({constructor: {on: 'table' as const, tag: 'audited'}})),
  )
  assert.equal(tagged.entities.find(item => item.id === 'table:/Customer')?.data?.constructor, true)
})

test('a pre-exported schema is written to stdout as it was written: its exact numbers and escaped keys stay', async () => {
  const root = await mkdtemp(path.join(tmpdir(), 'projections-prisma-written-'))
  try {
    const snapshot = {
      protocolVersion: 0,
      schema: 'database/v0',
      entities: [
        {id: 'table:/A', kind: 'table', label: 'A', data: {rows: {exactNumber: '9223372036854775807'}, note: {'~exactNumber': '12'}}},
        {id: 'column:table%3A%2FA/id', kind: 'column', label: 'id', data: {type: 'BigInt'}},
      ],
      relationships: [],
    }
    // With a byte order mark before it, which some tools write.
    await writeFile(path.join(root, 'schema.json'), `\uFEFF${JSON.stringify(snapshot)}`)
    const request = fixtureRequest(root, {inputs: {snapshot: 'schema.json'}})
    const run = spawnSync(process.execPath, [fileURLToPath(new URL('../src/run-schema.ts', import.meta.url))], {
      input: JSON.stringify(request),
      encoding: 'utf8',
    })
    assert.equal(run.status, 0, run.stderr)
    const written: unknown = JSON.parse(run.stdout)
    assert.deepEqual(written, {...snapshot, metadata: {authority: 'pre-exported database schema', snapshot: 'schema.json'}})
  } finally {
    await rm(root, {recursive: true, force: true})
  }
})
