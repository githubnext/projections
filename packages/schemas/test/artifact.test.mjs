import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import {test} from 'node:test'
import {
  artifactContract,
  artifactLayouts,
  artifactPath,
  artifactPathPattern,
  artifactProfiles,
  artifactProjectionIdPattern,
  artifactRoles,
  artifactVersion,
  artifactVersions,
} from '../dist/index.js'

const ids = ['api', 'api.verification', 'x'.repeat(87), 'y'.repeat(88), 'z'.repeat(100)]
const idPattern = new RegExp(artifactProjectionIdPattern, 'u')

test('the generated contract is the module, for the surfaces that read it as data', () => {
  const fixture = JSON.parse(readFileSync(new URL('../fixtures/artifact-contract.json', import.meta.url), 'utf8'))
  assert.deepEqual(fixture, structuredClone(artifactContract))
  assert.equal(artifactVersion, artifactVersions.at(-1))
})

test("the current layout gives every role's document of every ID its own path, within the manifest grammar", () => {
  for (const id of ids) assert.ok(idPattern.test(id), id)
  const paths = ids.flatMap(id => artifactRoles.map(role => artifactPath(id, role)))
  assert.equal(new Set(paths).size, paths.length)
  for (const role of artifactRoles) {
    const pattern = new RegExp(artifactPathPattern(role), 'u')
    for (const id of ids) {
      assert.match(artifactPath(id, role), pattern)
      // The file name is the ID and `.json`, at most 105 characters.
      assert.equal(artifactPath(id, role).split('/').at(-1), `${id}.json`)
    }
    // A role's pattern admits no other role's path.
    for (const other of artifactRoles.filter(item => item !== role)) {
      for (const id of ids) assert.doesNotMatch(artifactPath(id, other), pattern)
    }
  }
  // Each role has its own directory, and an ID has no `/`: the allocation is injective for any IDs.
  const prefixes = artifactRoles.map(role => artifactLayouts[artifactVersion][role].prefix)
  assert.equal(new Set(prefixes).size, prefixes.length)
  assert.ok(prefixes.every(prefix => prefix.endsWith('/') && prefix.indexOf('/') === prefix.length - 1))
})

test("version 0's layout, still read, is the one whose verification paths collide and overflow", () => {
  assert.equal(artifactPath('api', 'verification', 0), artifactPath('api.verification', 'extraction', 0))
  const pattern = new RegExp(artifactPathPattern('verification', 0), 'u')
  assert.match(artifactPath('x'.repeat(87), 'verification', 0), /^projections\/x{87}\.verification\.json$/u)
  assert.doesNotMatch(artifactPath('y'.repeat(88), 'extraction', 0), pattern)
})

test('the writer writes only what the CLI imports', () => {
  const {writer, cliImport} = artifactProfiles
  for (const key of ['projections', 'files', 'manifestBytes']) assert.ok(writer[key] <= cliImport[key], key)
  for (const role of artifactRoles) assert.ok(writer.documentBytes[role] <= cliImport.documentBytes[role], role)
  // A manifest and every role's document of each projection fit the file count.
  assert.ok(writer.files >= 1 + writer.projections * artifactRoles.length)
})
