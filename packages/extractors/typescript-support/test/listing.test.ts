import assert from 'node:assert/strict'
import {execFileSync} from 'node:child_process'
import {mkdir, mkdtemp, rm, writeFile} from 'node:fs/promises'
import {tmpdir} from 'node:os'
import path from 'node:path'
import {test, type TestContext} from 'node:test'
import {collectTypeScript} from './support.ts'

/** A project with one exported value, and an ignored build directory holding another package's declarations. */
const project = {
  '.gitignore': 'out/\n',
  'package.json': JSON.stringify({name: '@example/app', types: './index.ts'}),
  'index.ts': 'export const kept = 1\n',
  'out/package.json': JSON.stringify({name: '@example/built', types: './index.d.ts'}),
  'out/index.d.ts': 'export declare const built: number\n',
}

async function directory(t: TestContext): Promise<string> {
  const root = await mkdtemp(path.join(tmpdir(), 'projections-listing-'))
  t.after(() => rm(root, {recursive: true, force: true}))
  for (const [file, text] of Object.entries(project)) {
    await mkdir(path.dirname(path.join(root, file)), {recursive: true})
    await writeFile(path.join(root, file), text)
  }
  return root
}

const kept = 'ts-api:%40example%2Fapp:.:kept'
const built = 'ts-api:%40example%2Fbuilt:.:built'

/** The entities the helper reads at `root` as a materialized revision, as `npm run docs:generate` asks it to. */
async function ids(root: string): Promise<string[]> {
  const extraction = await collectTypeScript({
    extractor: 'typescript-public-api',
    files: [],
    input: {
      protocolVersion: 0,
      projection: {id: 'api', definition: {id: 'api', extractor: 'typescript-public-api', renderer: 'api', inputs: {}}},
      repository: {root, mode: 'materialized', revision: {kind: 'working-tree', ref: 'working-tree', commit: 'fixture', dirty: true}},
      capabilities: {trusted: false, network: false},
    },
  })
  return extraction.entities.map(entity => entity.id)
}

test('a Git checkout read as a materialized revision skips what Git ignores', async t => {
  const plain = await directory(t)
  assert.deepEqual(await ids(plain), [kept, built], 'a plain directory is walked whole')

  const checkout = await directory(t)
  execFileSync('git', ['init', '--quiet'], {cwd: checkout})
  assert.deepEqual(await ids(checkout), [kept], 'the ignored out/ is not read')
})
