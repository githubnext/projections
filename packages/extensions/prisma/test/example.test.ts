// The package's default extractor and a team's extractor built on it, run as Projections runs a custom extractor: one request on stdin, with
// `@githubnext/projections-sdk/extractor` preloaded, and one extraction or failure report on stdout.
import assert from 'node:assert/strict'
import {spawnSync} from 'node:child_process'
import path from 'node:path'
import test from 'node:test'
import {fileURLToPath} from 'node:url'
import {createRequire} from 'node:module'
import {extract} from '../src/index.ts'

const here = path.dirname(fileURLToPath(import.meta.url))
const repository = path.join(here, '../../../..')
/** What the runner preloads into an extractor it runs with `node`. */
const preload = path.join(repository, 'packages/cli/node/register.cjs')
const shop = path.join(here, 'fixtures/shop')
const files = ['prisma.config.ts', 'prisma/contract.json', 'prisma/contract.prisma']
/** The package's default extractor, as a definition's command names it in a project that installed it. */
const defaultExtractor = createRequire(import.meta.url).resolve('@githubnext/projections-prisma/run')
/** A team's extractor built on it: examples/extensions/prisma-soft-delete. */
const teamExtractor = path.join(repository, 'examples/extensions/prisma-soft-delete/.github/projections/schema/extract.ts')

/** An extraction's items by ID, checked: each is an object with an ID. */
function itemsById(value: unknown): Map<string, unknown> {
  const items = new Map<string, unknown>()
  for (const field of ['entities', 'relationships']) {
    const list: unknown = typeof value === 'object' && value !== null ? Reflect.get(value, field) : undefined
    assert.ok(Array.isArray(list), `the extraction has ${field}`)
    for (const item of list) {
      const id: unknown = typeof item === 'object' && item !== null ? Reflect.get(item, 'id') : undefined
      assert.equal(typeof id, 'string')
      items.set(String(id), item)
    }
  }
  return items
}

function run(script: string, inputs: Record<string, unknown>, trusted = false): {status: number | null; output: unknown; stderr: string} {
  const request = {
    protocolVersion: 0,
    projection: {id: 'schema', definition: {id: 'schema', extractor: {command: ['node', script]}, renderer: 'database', inputs}},
    repository: {root: shop, revision: {kind: 'working-tree', ref: 'WORKTREE', commit: 'fixture', dirty: false}},
    capabilities: {trusted, network: false},
  }
  const child = spawnSync(process.execPath, ['--require', preload, script], {
    input: JSON.stringify(request),
    encoding: 'utf8',
    env: {PATH: process.env.PATH},
  })
  return {status: child.status, output: child.stdout ? JSON.parse(child.stdout) : undefined, stderr: child.stderr}
}

test("the default extractor gives the default entry point's extraction", async () => {
  const {status, output} = run(defaultExtractor, {contract: 'prisma/contract.json'})
  assert.equal(status, 0)
  const expected = await extract({root: shop, files, inputs: {contract: 'prisma/contract.json'}, trusted: false})
  assert.deepEqual(itemsById(output), itemsById(expected))
})

test("a team's extension keeps every item the extension builds and adds its own", async () => {
  const {status, output} = run(teamExtractor, {contract: 'prisma/contract.json'})
  assert.equal(status, 0)
  const built = itemsById(await extract({root: shop, files, inputs: {contract: 'prisma/contract.json'}, trusted: false}))
  const extended = itemsById(output)
  for (const [id, item] of built) assert.deepEqual(extended.get(id), item, id)
  assert.deepEqual(
    [...extended.keys()].filter(id => !built.has(id)),
    ['soft-delete:customers', 'soft-deletes:soft-delete:customers->table:/customers'],
  )
})

test('a failure is a failure report naming what to do', () => {
  const {status, output, stderr} = run(defaultExtractor, {emit: true})
  assert.equal(status, 1)
  assert.match(JSON.stringify(output), /run with --trust/u)
  assert.match(stderr, /run with --trust/u)
})
