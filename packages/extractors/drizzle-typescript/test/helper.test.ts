// The drizzle-schema program the CLI ships: one bundled file, run with Node.js alone, as the built-in runs it. It reads
// as the library does, and imports nothing but Node.js built-ins (scripts/helper.mjs).
import assert from 'node:assert/strict'
import {spawnSync} from 'node:child_process'
import {existsSync} from 'node:fs'
import {copyFile, mkdtemp, readFile, rm} from 'node:fs/promises'
import {tmpdir} from 'node:os'
import {join} from 'node:path'
import {test} from 'node:test'
import {fixtureRequest} from '@githubnext/projections-sdk/extractor/testing'
import {isObject} from '../src/json.ts'
import {fixtures, revision} from './fixtures.ts'

const program = join(import.meta.dirname, '../dist/helper/drizzle-schema.mjs')

const byId = (items: unknown) =>
  Array.isArray(items) ? items.filter(isObject).toSorted((a, b) => String(a.id).localeCompare(String(b.id))) : items

test('the bundled program reads a history as the library does, away from this workspace', {skip: !existsSync(program)}, async t => {
  // Copied outside the workspace, so it can't reach this checkout's node_modules.
  const directory = await mkdtemp(join(tmpdir(), 'drizzle-program-'))
  t.after(() => rm(directory, {recursive: true, force: true}))
  const copy = join(directory, 'drizzle-schema.mjs')
  await copyFile(program, copy)

  for (const [name, root] of [
    ['postgresql-1.0-step-3', join(fixtures, 'library/postgresql/1.0')],
    ['postgresql-0.x-step-2', await revision(t, 'postgresql', '0.x', 2)],
    ['sqlite-1.0-step-2', join(fixtures, 'library/sqlite/1.0')],
  ] as const) {
    const run = spawnSync(process.execPath, [copy], {
      input: JSON.stringify(fixtureRequest(root).toJSON()),
      encoding: 'utf8',
      cwd: directory,
    })
    assert.equal(run.status, 0, run.stderr)
    const actual: unknown = JSON.parse(run.stdout)
    const expected: unknown = JSON.parse(await readFile(join(fixtures, 'expected', `${name}.json`), 'utf8'))
    assert.ok(isObject(actual) && isObject(expected))
    assert.deepEqual(byId(actual.entities), byId(expected.entities), name)
    assert.deepEqual(byId(actual.relationships), byId(expected.relationships), name)
    assert.deepEqual(actual.metadata, expected.metadata, name)
  }
})

test('the bundled program imports only Node.js built-ins', {skip: !existsSync(program)}, async () => {
  const text = await readFile(program, 'utf8')
  const imports = [...text.matchAll(/^import\s.*?from\s+['"]([^'"]+)['"]/gmu)].map(([, specifier]) => specifier)
  assert.deepEqual(
    imports.filter(specifier => !specifier?.startsWith('node:')),
    [],
  )
})
