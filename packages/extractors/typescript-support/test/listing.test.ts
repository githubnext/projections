import assert from 'node:assert/strict'
import {execFileSync} from 'node:child_process'
import {existsSync} from 'node:fs'
import {mkdir, mkdtemp, rm, writeFile} from 'node:fs/promises'
import {tmpdir} from 'node:os'
import path from 'node:path'
import {test, type TestContext} from 'node:test'
import {runHelper} from './helper.ts'
import {collectTypeScript} from './support.ts'

/** A project with one exported value, and an ignored build directory holding another package's declarations. */
const project = {
  '.gitignore': 'out/\n',
  'package.json': JSON.stringify({name: '@example/app', types: './index.ts'}),
  'index.ts': 'export const kept = 1\n',
  'out/package.json': JSON.stringify({name: '@example/built', types: './index.d.ts'}),
  'out/index.d.ts': 'export declare const built: number\n',
}

/** Windows forbids a file name that ends in a space; elsewhere a checkout's may, and Git's path for it keeps the space. */
const spaced = process.platform === 'win32' ? 'project' : 'project '

async function directory(t: TestContext, name = 'project'): Promise<string> {
  const base = await mkdtemp(path.join(tmpdir(), 'projections-listing-'))
  t.after(() => rm(base, {recursive: true, force: true}))
  const root = path.join(base, name)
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

  for (const name of new Set(['project', spaced])) {
    const checkout = await directory(t, name)
    execFileSync('git', ['init', '--quiet'], {cwd: checkout})
    assert.deepEqual(await ids(checkout), [kept], `the ignored out/ is not read in ${JSON.stringify(name)}`)
  }
})

test("the helper runs on a commit read from Git objects, without a checkout, and a built-in that loads the project's packages says it needs one", async t => {
  const root = await directory(t)
  const git = (args: string[]) => execFileSync('git', args, {cwd: root, encoding: 'utf8'}).trim()
  git(['init', '--quiet'])
  git(['add', '-A'])
  const tree = git(['write-tree'])
  const request = {
    protocolVersion: 0,
    projection: {id: 'services', definition: {id: 'services', extractor: 'nestjs-di', renderer: 'dependency-injection', inputs: {}}},
    repository: {
      mode: 'git-objects',
      git: {directory: path.join(root, '.git'), tree},
      revision: {kind: 'commit', ref: 'HEAD', commit: tree, dirty: false},
    },
    capabilities: {trusted: true, network: false},
  }
  const {status, stderr} = await runHelper('nestjs-di', request, undefined)
  assert.equal(status, 1)
  assert.match(stderr, /nestjs-di resolves the project's installed packages, which this run does not provide/u)
  const invalid = await runHelper('nestjs-di', {...request, repository: {...request.repository, root}}, undefined)
  assert.match(invalid.stderr, /Invalid extractor worker request/u)
})

/** The helper's run of `typescript-public-api` on the checkout `root` read in place, with `PROJECTIONS_GIT` as `git`. */
async function inPlace(root: string, git: string): Promise<{status: number | null; stderr: string}> {
  const request = {
    protocolVersion: 0,
    projection: {id: 'api', definition: {id: 'api', extractor: 'typescript-public-api', renderer: 'api', inputs: {}}},
    repository: {root, mode: 'in-place', revision: {kind: 'working-tree', ref: 'working-tree', commit: 'fixture', dirty: true}},
    capabilities: {trusted: false, network: false},
  }
  const saved = process.env.PROJECTIONS_GIT
  process.env.PROJECTIONS_GIT = git
  try {
    return await runHelper('typescript-public-api', request, undefined)
  } finally {
    if (saved === undefined) delete process.env.PROJECTIONS_GIT
    else process.env.PROJECTIONS_GIT = saved
  }
}

test(
  'a checkout is listed with the Git PROJECTIONS_GIT names, never the one on PATH',
  {skip: process.platform === 'win32' && 'the stand-in Git is a shell script'},
  async t => {
    const root = await directory(t)
    execFileSync('git', ['init', '--quiet'], {cwd: root})
    // A stand-in at a path nowhere on PATH, which still holds the machine's Git.
    const stub = path.join(path.dirname(root), 'stand-in-git')
    const marker = `${stub}.ran`
    await writeFile(stub, `#!/bin/sh\ntouch '${marker}'\nexit 1\n`, {mode: 0o755})
    const {status} = await inPlace(root, stub)
    assert.notEqual(status, 0)
    assert.ok(existsSync(marker), 'the named Git ran')
  },
)

test('with no Git found, listing a checkout refuses rather than run one by name', async t => {
  const root = await directory(t)
  execFileSync('git', ['init', '--quiet'], {cwd: root})
  // The bridge says it found no Git outside the repository: one on PATH never runs in its place.
  const {status, stderr} = await inPlace(root, '-')
  assert.notEqual(status, 0)
  assert.match(stderr, /git is needed on PATH, outside the repository: install Git/u)
})

test('with no Git found, a materialized revision in a checkout refuses rather than walk what Git ignores', async t => {
  const checkout = await directory(t)
  execFileSync('git', ['init', '--quiet'], {cwd: checkout})
  const saved = process.env.PROJECTIONS_GIT
  process.env.PROJECTIONS_GIT = '-'
  try {
    // The bridge says it found no Git outside the repository: the checkout's ignored out/ is never read as a source.
    await assert.rejects(ids(checkout), /git is needed on PATH, outside the repository: install Git/u)
    // A plain directory, with no .git at or above it, is walked as before.
    assert.deepEqual(await ids(await directory(t)), [kept, built])
  } finally {
    if (saved === undefined) delete process.env.PROJECTIONS_GIT
    else process.env.PROJECTIONS_GIT = saved
  }
})
