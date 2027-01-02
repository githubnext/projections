import assert from 'node:assert/strict'
import {readdir, readFile, writeFile} from 'node:fs/promises'
import {join} from 'node:path'
import {test} from 'node:test'
import type {BuiltExtraction} from '@githubnext/projections-sdk/extractor'
import {fixtureRequest, isolated} from '@githubnext/projections-sdk/extractor/testing'
import {extract} from '../src/index.ts'
import {isObject} from '../src/json.ts'
import {fixtures, revision} from './fixtures.ts'

function run(root: string) {
  return isolated(() => extract(fixtureRequest(root, {trusted: true})))
}

function compareItems(actual: BuiltExtraction['entities'] | BuiltExtraction['relationships'], expected: unknown) {
  assert.ok(Array.isArray(expected))
  const items: unknown[] = expected
  const byId = new Map(actual.map(item => [item.id, item] as const))
  assert.equal(byId.size, items.length)
  for (const item of items) {
    assert.ok(isObject(item) && typeof item.id === 'string')
    assert.deepEqual(byId.get(item.id), item, item.id)
  }
}

for (const [dialect, steps] of Object.entries({postgresql: 3, mysql: 2, sqlite: 2})) {
  for (const format of ['0.x', '1.0']) {
    for (let step = 1; step <= steps; step++) {
      const name = `${dialect}-${format}-step-${step}`
      test(`${name} matches the Rust graph, source locations and metadata`, async t => {
        const actual = await run(await revision(t, dialect, format, step))
        const file = join(fixtures, 'expected', `${name}.json`)
        // A deliberate change to what the built-in writes: review each difference before committing it.
        if (process.env.PROJECTIONS_UPDATE_GOLDEN === '1') await writeFile(file, `${JSON.stringify(actual, null, 2)}\n`)
        const expected: unknown = JSON.parse(await readFile(file, 'utf8'))
        assert.ok(isObject(expected))
        assert.equal(actual.presence, 'present')
        assert.equal(actual.schema, 'database/v0')
        assert.deepEqual(actual.metadata, expected.metadata)
        compareItems(actual.entities, expected.entities)
        compareItems(actual.relationships, expected.relationships)
      })
    }
  }
}

test('PostgreSQL 0.x keeps source lines when a table key omits the public schema', async t => {
  const root = await revision(t, 'postgresql', '0.x', 1)
  const file = join(root, 'drizzle/meta/0000_snapshot.json')
  const text = await readFile(file, 'utf8')
  assert.match(text, /"public\.books":/u)
  await writeFile(file, text.replace('"public.books":', '"books":'))

  const expected: unknown = JSON.parse(await readFile(join(fixtures, 'expected/postgresql-0.x-step-1.json'), 'utf8'))
  assert.ok(isObject(expected))
  const actual = await run(root)
  compareItems(actual.entities, expected.entities)
  compareItems(actual.relationships, expected.relationships)
})

test('the loan column and its foreign key point to the altered keys even when lines shift', async t => {
  const root = await revision(t, 'postgresql', '1.0', 2)
  const before = await run(await revision(t, 'postgresql', '1.0', 1))
  const folder = (await readdir(join(root, 'drizzle'))).find(name => name.endsWith('_step_2'))
  assert.ok(folder)
  const path = `drizzle/${folder}/snapshot.json`
  const source = `\n\n${await readFile(join(root, path), 'utf8')}`
  await writeFile(join(root, path), source)
  const after = await run(root)
  const member = (doc: BuiltExtraction) => doc.entities.find(item => item.id === 'column:table%3Alending%2Floans/member_id')
  const key = (doc: BuiltExtraction) => doc.entities.find(item => item.label === 'loans_member_fk')
  assert.equal(member(before)?.data?.nullable, true)
  assert.equal(member(after)?.data?.nullable, false)
  assert.equal(key(before)?.data?.onDelete, 'set null')
  assert.equal(key(after)?.data?.onDelete, 'cascade')

  for (const [entity, pattern] of [
    [member(after), /"key": "columns.*member_id/u],
    [key(after), /"key": "fks.*loans_member_fk/u],
  ] as const) {
    const evidence = entity?.evidence?.[0]
    assert.ok(evidence?.location)
    assert.equal(evidence.source, path)
    assert.match(source.split('\n')[evidence.location.line - 1] ?? '', pattern)
  }
})

test('PostgreSQL renames carry the primary key, index and foreign key to titles.title_id', async () => {
  const {entities} = await run(join(fixtures, 'rename'))
  const data = (label: string) => entities.find(item => item.label === label)?.data
  assert.equal(data('title_id')?.table, 'table:public/titles')
  assert.equal(data('title_id')?.primaryKey, true)
  assert.deepEqual(data('books_id_idx')?.columns, ['title_id'])
  assert.equal(data('loans_book_fk')?.target, 'table:public/titles')
  assert.deepEqual(data('loans_book_fk')?.references, ['title_id'])
  const primary = entities.find(item => item.data?.table === 'table:public/titles' && item.data.type === 'primary-key')
  assert.match(primary?.evidence?.[0]?.source ?? '', /_before\/snapshot\.json$/u)
  assert.equal(primary?.evidence?.[0]?.location?.line, 170)
  assert.ok(!entities.some(item => item.id === 'table:public/books'))
})

test('a PostgreSQL schema with long constraint names and backslashes in strings reads the same from 0.x and 1.0', async () => {
  const legacy = await run(join(fixtures, 'edge-cases/0.x'))
  const current = await run(join(fixtures, 'edge-cases/1.0'))
  const items = ({entities, relationships}: BuiltExtraction) =>
    [...entities, ...relationships].map(({evidence: _source, ...item}) => item).toSorted((a, b) => a.id.localeCompare(b.id))
  assert.deepEqual(items(legacy), items(current))

  // PostgreSQL keeps 63 bytes of a name; a name drizzle-kit made, whole, cut or hashed, isn't shown.
  const keys = legacy.entities.filter(item => item.data?.type === 'foreign-key')
  const names = keys.map(item => [item.data?.columns, item.data?.databaseName])
  assert.deepEqual(
    names.toSorted((a, b) => JSON.stringify(a).localeCompare(JSON.stringify(b))),
    [
      [['requester_member_id'], 'interlibrary_loan_requests_awaiting_review_requester_member_ref'],
      [['reviewing_librarian_member_id_first'], null],
      [['reviewing_librarian_member_id_second'], null],
    ],
  )
  assert.equal(new Set(keys.map(item => item.id)).size, keys.length)

  // Unique, index and check names show as PostgreSQL stores them too; their IDs keep the whole name.
  const named = (type: string) =>
    legacy.entities
      .filter(item => item.data?.type === type && item.data.table === 'table:public/library_members')
      .map(item => [item.label, item.data?.databaseName])
      .toSorted((a, b) => JSON.stringify(a).localeCompare(JSON.stringify(b)))
  assert.deepEqual(named('unique'), [
    ['library_members_card_number_must_be_unique_across_every_branch_', 'library_members_card_number_must_be_unique_across_every_branch_'],
    ['unique (preferred_interlibrary_pickup_branch_identifier)', null],
  ])
  assert.deepEqual(named('index'), [
    ['library_members_label_and_separator_lookup_for_the_review_dashb', 'library_members_label_and_separator_lookup_for_the_review_dashb'],
    ['members_label_idx', 'members_label_idx'],
  ])
  assert.deepEqual(named('check'), [
    ['library_members_card_number_is_present_whenever_a_label_has_bee', undefined],
    ['members_label_check', undefined],
  ])
  assert.ok(legacy.entities.some(item => item.id.endsWith('/library_members_label_and_separator_lookup_for_the_review_dashboard')))

  const expected = String.raw`"separator" <> '\' AND "label" <> 'see "library_members"."label"'`
  const byLabel = (label: string) => legacy.entities.find(item => item.label === label)?.data
  assert.equal(byLabel('members_label_check')?.expression, expected)
  assert.equal(byLabel('members_label_idx')?.where, expected)
})
