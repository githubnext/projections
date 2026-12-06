import assert from 'node:assert/strict'
import {spawnSync} from 'node:child_process'
import {createHash} from 'node:crypto'
import {mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync} from 'node:fs'
import {tmpdir} from 'node:os'
import {dirname, join} from 'node:path'
import {after, test} from 'node:test'
import {buildSite, compareVersions, liveProblems, releaseTags, siteManifest, writeSite} from '../scripts/site.mjs'

const base = 'https://schemas.example.test/'
const scratch = mkdtempSync(join(tmpdir(), 'projections-site-'))
after(() => rmSync(scratch, {recursive: true, force: true}))

function git(directory, ...args) {
  const result = spawnSync(
    'git',
    ['-c', 'user.name=test', '-c', 'user.email=test@example.invalid', '-c', 'commit.gpgSign=false', '-c', 'tag.gpgSign=false', ...args],
    {cwd: directory, encoding: 'utf8'},
  )
  assert.equal(result.status, 0, result.stderr)
}

const schema = (path, properties = {}) => ({
  $schema: 'https://json-schema.org/draft/2020-12/schema',
  $id: `${base}${path}`,
  type: 'object',
  properties,
})

/** A repository whose tags commit `schemas` (path → schema) to packages/schemas/schemas/, in order. */
function repository(name, releases) {
  const directory = join(scratch, name)
  mkdirSync(directory)
  git(directory, 'init', '--quiet')
  for (const [tag, schemas] of releases) {
    rmSync(join(directory, 'packages'), {recursive: true, force: true})
    for (const [path, value] of Object.entries(schemas)) {
      const file = join(directory, 'packages/schemas/schemas', path)
      mkdirSync(dirname(file), {recursive: true})
      writeFileSync(file, `${JSON.stringify(value, null, 2)}\n`)
    }
    git(directory, 'add', '--all')
    git(directory, 'commit', '--quiet', '--allow-empty', '-m', tag)
    git(directory, 'tag', '-a', '-m', tag, tag)
  }
  return directory
}

const stable = {
  'graph/v0.json': schema('graph/v0.json', {nodes: {$ref: `${base}vocabularies/runtime/v0.json#/$defs/node`}}),
  'vocabularies/runtime/v0.json': {...schema('vocabularies/runtime/v0.json'), $defs: {node: {type: 'string'}}},
}
// Adds a definition to the vocabulary, which the graph refers to, and a new major version of the graph.
const prerelease = {
  'graph/v0.json': schema('graph/v0.json', {
    nodes: {$ref: `${base}vocabularies/runtime/v0.json#/$defs/node`},
    edges: {$ref: `${base}vocabularies/runtime/v0.json#/$defs/edge`},
  }),
  'graph/v1.json': schema('graph/v1.json'),
  'vocabularies/runtime/v0.json': {...schema('vocabularies/runtime/v0.json'), $defs: {node: {type: 'string'}, edge: {type: 'string'}}},
}
const bytes = value => Buffer.from(`${JSON.stringify(value, null, 2)}\n`)

test('a release publishes snapshots, and the newest stable release provides each schema at its ID', () => {
  const directory = repository('releases', [
    ['v0.1.0', stable],
    ['v0.2.0-beta.1', prerelease],
  ])
  git(directory, 'tag', 'v0') // A major version tag, not a release.
  assert.deepEqual(
    releaseTags(directory).map(({tag}) => tag),
    ['v0.1.0', 'v0.2.0-beta.1'],
  )

  const site = buildSite(directory, base)
  assert.deepEqual(site.problems, [])
  // Its snapshots name what only its stable release publishes at their IDs.
  assert.deepEqual(site.notes, [
    `graph/v0/0.2.0-beta.1.json names ${base}vocabularies/runtime/v0.json#/$defs/edge, which doesn't resolve in the site until a stable release publishes it`,
    `graph/v1/0.2.0-beta.1.json names ${base}graph/v1.json, which isn't in the site until a stable release publishes it`,
  ])
  assert.deepEqual(
    [...site.files.keys()],
    [
      'graph/v0.json',
      'graph/v0/0.1.0.json',
      'graph/v0/0.2.0-beta.1.json',
      'graph/v1/0.2.0-beta.1.json',
      'vocabularies/runtime/v0.json',
      'vocabularies/runtime/v0/0.1.0.json',
      'vocabularies/runtime/v0/0.2.0-beta.1.json',
    ],
  )
  assert.deepEqual(site.files.get('graph/v0.json'), {bytes: bytes(stable['graph/v0.json']), release: '0.1.0', snapshot: false})
  assert.deepEqual(site.files.get('graph/v0/0.2.0-beta.1.json').bytes, bytes(prerelease['graph/v0.json']))

  const out = join(scratch, 'site')
  writeSite(site, out)
  assert.equal(readFileSync(join(out, 'CNAME'), 'utf8'), 'schemas.example.test\n')
  assert.equal(readFileSync(join(out, '.nojekyll'), 'utf8'), '')
  assert.deepEqual(readFileSync(join(out, 'graph/v0/0.1.0.json')), bytes(stable['graph/v0.json']))
  const index = readFileSync(join(out, 'index.html'), 'utf8')
  assert.match(index, /<a href="graph\/v0.json"><code>graph\/v0.json<\/code><\/a> <span class="release">0.1.0<\/span>/u)
  assert.match(index, /<code>graph\/v1.json<\/code> <span class="release">no stable release yet<\/span>/u)
  assert.match(index, /<a href="graph\/v0\/0.2.0-beta.1.json">0.2.0-beta.1<\/a>, <a href="graph\/v0\/0.1.0.json">0.1.0<\/a>/u)
  assert.deepEqual(JSON.parse(readFileSync(join(out, 'index.json'), 'utf8')), siteManifest(site))

  // A tag whose release isn't published, still awaiting approval say, is left out.
  const approved = buildSite(directory, base, {published: new Set(['v0.1.0'])})
  assert.deepEqual(approved.problems, [])
  assert.deepEqual(approved.notes, ["v0.2.0-beta.1 isn't a published release, so it's left out"])
  assert.deepEqual(
    approved.releases.map(({tag}) => tag),
    ['v0.1.0'],
  )
  assert.ok(!approved.files.has('graph/v0/0.2.0-beta.1.json'))
  assert.deepEqual(buildSite(directory, base, {published: new Set(['v0.1.0', 'v0.2.0-beta.1', 'v0.3.0'])}).problems, [
    "v0.3.0 is a published release, but its tag isn't here",
  ])
})

test('a stable release replaces each schema at its ID, and an unresolved ID stops the site', () => {
  const directory = repository('stable', [
    ['v0.1.0', stable],
    ['v0.2.0-beta.1', prerelease],
    ['v0.2.0', prerelease],
  ])
  const site = buildSite(directory, base)
  assert.deepEqual(site.problems, [])
  assert.deepEqual(site.notes, [])
  assert.equal(site.files.get('graph/v0.json').release, '0.2.0')
  assert.ok(site.files.has('graph/v1.json'))

  const broken = repository('broken', [['v0.1.0', {'graph/v0.json': schema('graph/v0.json', {nodes: {$ref: `${base}missing/v0.json`}})}]])
  assert.deepEqual(buildSite(broken, base).problems, [
    `v0.1.0: graph/v0.json refers to ${base}missing/v0.json, which isn't published`,
    `graph/v0.json names ${base}missing/v0.json, which isn't in the site`,
    `graph/v0/0.1.0.json names ${base}missing/v0.json, which isn't in the site`,
  ])

  // A stable release can't remove a definition an earlier snapshot refers to at its ID.
  const removed = repository('removed', [
    ['v0.1.0', stable],
    [
      'v0.2.0',
      {
        'graph/v0.json': schema('graph/v0.json'),
        'vocabularies/runtime/v0.json': schema('vocabularies/runtime/v0.json'),
      },
    ],
  ])
  assert.deepEqual(buildSite(removed, base).problems, [
    `graph/v0/0.1.0.json names ${base}vocabularies/runtime/v0.json#/$defs/node, which doesn't resolve in the site`,
  ])
})

test('a published snapshot can never change or disappear', async () => {
  const site = buildSite(
    repository('live', [
      ['v0.1.0', stable],
      ['v0.2.0-beta.1', prerelease],
    ]),
    base,
  )
  site.run = '2-1'
  const respond = (status, body = '') => new Response(status === 404 ? 'Not found' : body, {status})
  // Serves each index.json in turn, then the last one again, as a cache would until it refreshes.
  const serving = (...manifests) => {
    const reads = []
    const fetchUrl = async url => {
      reads.push(String(url))
      const manifest = manifests[Math.min(reads.length, manifests.length) - 1]
      return manifest ? respond(200, JSON.stringify(manifest)) : respond(404)
    }
    return {reads, fetchUrl}
  }
  const live = (fetchUrl, options = {}) =>
    liveProblems(site, {fetchUrl, deployedRun: '2-1', attempts: 3, wait: resolve => resolve(), ...options})

  const current = serving(siteManifest(site))
  assert.deepEqual(await live(current.fetchUrl), {problems: [], notes: []})
  assert.deepEqual(current.reads, [`${base}index.json`])

  const published = siteManifest(site)
  const changed = published.files.find(({path}) => path === 'graph/v0/0.1.0.json')
  changed.sha256 = createHash('sha256').update('something else').digest('hex')
  published.files.push({path: 'graph/v0/0.0.9.json', release: '0.0.9', snapshot: true, sha256: changed.sha256})
  // Schemas at their IDs change with stable releases.
  published.files.find(({path}) => path === 'graph/v0.json').sha256 = changed.sha256
  assert.deepEqual((await live(serving(published).fetchUrl)).problems, [
    'graph/v0/0.1.0.json is published with different content; snapshots are immutable',
    "graph/v0/0.0.9.json is published, but this site doesn't have it; snapshots are never removed",
  ])

  // A cached index.json from before the latest deployment is read again until it's that deployment's.
  const stale = {...siteManifest(site), run: '1-1', files: []}
  const refreshed = serving(stale, undefined, published)
  assert.equal((await live(refreshed.fetchUrl)).problems.length, 2)
  assert.equal(refreshed.reads.length, 3)
  assert.deepEqual((await live(serving(stale).fetchUrl)).problems, [
    `${base}index.json is from run attempt 1-1, not from 2-1, which deployed the site`,
  ])

  // Without a readable inventory nothing is compared, which only the first deployment may do.
  const failing = code => async () => {
    throw new TypeError('fetch failed', {cause: {code}})
  }
  for (const code of ['ENOTFOUND', 'ECONNRESET']) {
    assert.deepEqual(await live(failing(code)), {problems: [`${base}index.json couldn't be read: ${code}`], notes: []})
  }
  assert.deepEqual(await live(failing('ENOTFOUND'), {deployedRun: undefined}), {
    problems: ['No deployment of the site was found to compare with; run the first deployment with bootstrap'],
    notes: [],
  })
  assert.deepEqual(await live(failing('ENOTFOUND'), {deployedRun: undefined, bootstrap: true}), {
    problems: [],
    notes: ['The first deployment: nothing is published yet to compare'],
  })
  assert.deepEqual(await live(failing('ENOTFOUND'), {bootstrap: true}), {
    problems: ['run attempt 2-1 has already deployed the site; bootstrap is only for the first deployment'],
    notes: [],
  })
})

test('versions sort by precedence', () => {
  const versions = ['1.0.0', '0.10.0', '0.2.0', '1.0.0-beta.11', '1.0.0-beta.2', '1.0.0-alpha', '1.0.0-alpha.1', '1.0.0-rc.1']
  assert.deepEqual(versions.toSorted(compareVersions), [
    '0.2.0',
    '0.10.0',
    '1.0.0-alpha',
    '1.0.0-alpha.1',
    '1.0.0-beta.2',
    '1.0.0-beta.11',
    '1.0.0-rc.1',
    '1.0.0',
  ])
})
