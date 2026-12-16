import test from 'node:test'
import assert from 'node:assert/strict'
import {mkdtempSync, readFileSync, readdirSync, rmSync, statSync} from 'node:fs'
import {tmpdir} from 'node:os'
import path from 'node:path'
import {fakeGitHub as fakeGitDatabase} from './fake-github.mjs'
import {fakeGitHub as fakePullRequestApi} from './fake-pull-request-api.mjs'
import {writeState} from './state-file.mjs'

const repository = 'octo-org/delivery'
const commit = 'c'.repeat(40)

// Each fake the end-to-end check runs as a server, and where it keeps its branches.
const fakes = [
  ['the Git database stand-in', onRequest => fakeGitDatabase({repository, onRequest}), api => api.refs],
  ['the pull request API stand-in', onRequest => fakePullRequestApi(repository, {onRequest}), api => api.state.refs],
]

for (const [name, start, refs] of fakes) {
  test(`${name} records what a request changed before it answers it`, async () => {
    const seen = []
    const api = await start(response => seen.push({sent: response.headersSent, branch: refs(api).get('snapshots')}))
    try {
      const response = await fetch(`${api.url}/repos/${repository}/git/refs`, {
        method: 'POST',
        headers: {'content-type': 'application/json'},
        body: JSON.stringify({ref: 'refs/heads/snapshots', sha: commit}),
      })
      assert.equal(response.status, 201)
      // A server that wrote its state after answering would let the client read it before the change was there.
      assert.deepEqual(seen, [{sent: false, branch: commit}])
    } finally {
      api.close()
    }
  })
}

test('a state file is replaced whole, never rewritten in place', () => {
  const directory = mkdtempSync(path.join(tmpdir(), 'projections-fake-state-'))
  try {
    const file = path.join(directory, 'state.json')
    writeState(file, {refs: {main: 'a'}})
    const previous = statSync(file, {bigint: true}).ino
    writeState(file, {refs: {main: 'b'}})
    // A new file took its place: a reader of the previous one never sees it truncated, as it would were it rewritten in place.
    assert.notEqual(statSync(file, {bigint: true}).ino, previous)
    assert.deepEqual(JSON.parse(readFileSync(file, 'utf8')), {refs: {main: 'b'}})
    assert.deepEqual(readdirSync(directory), ['state.json'])
  } finally {
    rmSync(directory, {recursive: true, force: true})
  }
})
