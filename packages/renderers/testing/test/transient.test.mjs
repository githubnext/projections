// openStage's and checkScenario's retry for a transient network error (playwright/transient.ts): once, in a fresh stage,
// and only when a request of the page failed with one, or the attempt's error names one.
import assert from 'node:assert/strict'
import {EventEmitter} from 'node:events'
import {test} from 'node:test'
import {retryingTransient} from '../dist/playwright/transient.js'

/** A request that failed with `errorText`, as Playwright's `requestfailed` passes it. */
const failedRequest = (url, errorText) => ({url: () => url, failure: () => ({errorText})})

const rendererDocument = 'http://127.0.0.1:1/custom-renderers/a/fixtures/b/index.html'
const notReady = new Error('The renderer did not become ready within 10 seconds')

/** A page, the attempts made of it (whether each was fresh) and the retries reported. */
function setup() {
  const page = new EventEmitter()
  const attempts = []
  const retries = []
  const retried = (what, failures) => retries.push({what, failures})
  return {page, attempts, retries, retried}
}

test('an attempt that fails after a request met a transient network error runs once more, in a fresh stage', async () => {
  const {page, attempts, retries, retried} = setup()
  const value = await retryingTransient(
    page,
    'openStage',
    async fresh => {
      attempts.push(fresh)
      if (fresh) return 'stage'
      page.emit('requestfailed', failedRequest(rendererDocument, 'net::ERR_NO_BUFFER_SPACE'))
      throw notReady
    },
    {retried},
  )
  assert.equal(value, 'stage')
  assert.deepEqual(attempts, [false, true])
  assert.deepEqual(retries, [{what: 'openStage', failures: [`${rendererDocument}: net::ERR_NO_BUFFER_SPACE`]}])
  assert.equal(page.listenerCount('requestfailed'), 0)
})

test('a failure without a transient network error is the test’s, at once', async () => {
  for (const errorText of [undefined, 'net::ERR_ABORTED', 'net::ERR_CONNECTION_REFUSED']) {
    const {page, attempts, retries, retried} = setup()
    const attempt = async fresh => {
      attempts.push(fresh)
      if (errorText) page.emit('requestfailed', failedRequest(rendererDocument, errorText))
      throw notReady
    }
    await assert.rejects(retryingTransient(page, 'openStage', attempt, {retried}), notReady)
    assert.deepEqual(attempts, [false])
    assert.deepEqual(retries, [])
  }
})

test('a retry that fails too is the test’s', async () => {
  const {page, attempts, retried} = setup()
  const attempt = async fresh => {
    attempts.push(fresh)
    page.emit('requestfailed', failedRequest(rendererDocument, 'net::ERR_NO_BUFFER_SPACE'))
    throw notReady
  }
  await assert.rejects(retryingTransient(page, 'openStage', attempt, {retried}), notReady)
  assert.deepEqual(attempts, [false, true])
})

test('a transient network error before the attempt, or during one that succeeds, changes nothing', async () => {
  const {page, attempts, retries, retried} = setup()
  page.emit('requestfailed', failedRequest(rendererDocument, 'net::ERR_NO_BUFFER_SPACE'))
  const value = await retryingTransient(
    page,
    'openStage',
    async fresh => {
      attempts.push(fresh)
      page.emit('requestfailed', failedRequest('http://127.0.0.1:1/favicon.ico', 'net::ERR_NO_BUFFER_SPACE'))
      return 'stage'
    },
    {retried},
  )
  assert.equal(value, 'stage')
  assert.deepEqual(attempts, [false])
  assert.deepEqual(retries, [])
  await assert.rejects(
    retryingTransient(page, 'openStage', async () => {
      throw notReady
    }),
    notReady,
  )
})

test('an error that names a transient network error, such as a page.goto that met one, is retried too', async () => {
  const {page, attempts, retries, retried} = setup()
  const gotoFailed = new Error('page.goto: net::ERR_NO_BUFFER_SPACE at http://127.0.0.1:1/?view=stage\nCall log:')
  const value = await retryingTransient(
    page,
    'checkScenario',
    async fresh => {
      attempts.push(fresh)
      if (!fresh) throw gotoFailed
      return []
    },
    {retried},
  )
  assert.deepEqual(value, [])
  assert.deepEqual(attempts, [false, true])
  assert.deepEqual(retries, [{what: 'checkScenario', failures: ['page.goto: net::ERR_NO_BUFFER_SPACE at http://127.0.0.1:1/?view=stage']}])
})

test('an attempt that resolves failed, as checks report a frame that never became ready, is retried only after a transient error', async () => {
  const failedChecks = [{status: 'fail', details: ['The renderer did not become ready within 10 seconds']}]
  const failed = results => results.some(result => result.status === 'fail')
  for (const [errorText, expected] of [
    ['net::ERR_NO_BUFFER_SPACE', [false, true]],
    ['net::ERR_ABORTED', [false]],
  ]) {
    const {page, attempts, retried} = setup()
    const value = await retryingTransient(
      page,
      'checkScenario',
      async fresh => {
        attempts.push(fresh)
        if (fresh) return []
        page.emit('requestfailed', failedRequest(rendererDocument, errorText))
        return failedChecks
      },
      {failed, retried},
    )
    assert.deepEqual(attempts, expected)
    assert.deepEqual(value, expected.length === 2 ? [] : failedChecks)
  }
})
