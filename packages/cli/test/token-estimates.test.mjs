// The token estimator's ports agree with the reference (packages/tokens): every case of
// packages/schemas/fixtures/token-estimates.json runs through the Python module and through the Node module the runner
// gives extractors (packages/cli/node/extractor.mjs, bundled from the TypeScript SDK), and each gives the crate's
// estimate and pieces, or its message. The Go SDK runs the same cases in its own tests.
import assert from 'node:assert/strict'
import {spawnSync} from 'node:child_process'
import {readFileSync} from 'node:fs'
import {fileURLToPath} from 'node:url'
import {test} from 'node:test'

const path = relative => fileURLToPath(new URL(relative, import.meta.url))
const fixture = path('../../schemas/fixtures/token-estimates.json')
const {cases} = JSON.parse(readFileSync(fixture, 'utf8'))
const environment = {PATH: process.env.PATH, ...(process.env.SystemRoot ? {SystemRoot: process.env.SystemRoot} : {})}

const python = ['python3', 'python'].find(
  name => spawnSync(name, ['-c', 'import sys; assert sys.version_info >= (3, 9)'], {env: environment}).status === 0,
)

test('the Python module estimates every case as the reference does', {skip: python ? false : 'no Python 3.9 or later'}, () => {
  const run = spawnSync(python, [path('token-estimates/driver.py'), fixture], {
    env: {...environment, PYTHONPATH: path('../python'), PYTHONDONTWRITEBYTECODE: '1', PYTHONIOENCODING: 'utf8'},
    encoding: 'utf8',
  })
  assert.equal(run.status, 0, run.stderr)
  const answers = JSON.parse(run.stdout)
  for (const testCase of cases) {
    const answer = answers[testCase.id]
    if (testCase.error) assert.deepEqual(answer, {error: testCase.error}, testCase.id)
    else {
      assert.deepEqual(answer.expected, testCase.expected, testCase.id)
      if (testCase.pieces) assert.deepEqual(answer.pieces, testCase.pieces, testCase.id)
    }
  }
})

test('the Node module the runner gives extractors estimates every case as the reference does', async () => {
  const {estimateTokens} = await import('../node/extractor.mjs')
  for (const testCase of cases) {
    const settings = {estimator: testCase.estimator, ...(testCase.family ? {family: testCase.family} : {})}
    if (testCase.error) assert.throws(() => estimateTokens(testCase.text, settings), {message: testCase.error}, testCase.id)
    else assert.deepEqual(estimateTokens(testCase.text, settings), testCase.expected, testCase.id)
  }
})
