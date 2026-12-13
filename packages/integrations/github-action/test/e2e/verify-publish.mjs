// Checks what the publish command committed of the Action's snapshots for fixture.mjs's pull request, to the stand-in
// for GitHub's API (test/fake-github.mjs) the end-to-end check ran it against: one commit on the dedicated branch,
// holding each snapshot under pull/1/, byte for byte, and image URLs pinned to it.
//
//   node packages/integrations/github-action/test/e2e/verify-publish.mjs STATE SNAPSHOTS_DIRECTORY BRANCH COMMIT IMAGES
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import path from 'node:path'
import {gitBlobSha, snapshotIndex} from '../../src/lib.mjs'

const [statePath, snapshots, branch, commit, images] = process.argv.slice(2)
if (!images) throw new Error('Usage: verify-publish.mjs STATE SNAPSHOTS_DIRECTORY BRANCH COMMIT IMAGES')
const state = JSON.parse(readFileSync(statePath, 'utf8'))
assert.equal(state.refs[branch], commit, `publish's commit output is ${branch}'s tip`)
const committed = state.commits[commit]
assert.deepEqual(committed.parents, [], `${branch} was created without history`)
const index = JSON.parse(readFileSync(path.join(snapshots, snapshotIndex), 'utf8'))
const expected = Object.fromEntries(
  index.snapshots.map(snapshot => [`pull/1/${snapshot.path}`, gitBlobSha(readFileSync(path.join(snapshots, snapshot.path)))]),
)
assert.deepEqual(committed.files, expected)
const urls = JSON.parse(images)
assert.deepEqual(Object.keys(urls).toSorted(), index.snapshots.map(snapshot => snapshot.path).toSorted())
for (const [name, url] of Object.entries(urls)) assert.ok(url.endsWith(`/raw/${commit}/pull/1/${name}`), url)
console.log(`publish committed ${index.snapshots.length} snapshots to ${branch} as ${commit.slice(0, 7)}`)
