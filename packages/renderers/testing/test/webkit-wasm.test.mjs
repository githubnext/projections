import assert from 'node:assert/strict'
import {mkdtempSync, readFileSync} from 'node:fs'
import {tmpdir} from 'node:os'
import {join} from 'node:path'
import {test} from 'node:test'
import WebKitWasmReporter, {retryVerdict} from '../dist/playwright/webkit-wasm.js'

const attempt = (status, ...messages) => ({status, errors: messages.map(message => ({message}))})
/** A test in a `browser` project whose attempts were `results`, with Playwright's outcome for them. */
function testIn(browser, title, ...results) {
  const statuses = results.map(result => result.status)
  const outcome = statuses.at(-1) !== 'passed' ? 'unexpected' : statuses.length > 1 ? 'flaky' : 'expected'
  return {
    titlePath: () => ['', `${browser}-desktop`, 'file-packing.spec.ts', title],
    parent: {project: () => ({use: {defaultBrowserType: browser}})},
    outcome: () => outcome,
    results,
  }
}
const inWebKit = (title, ...results) => testIn('webkit', title, ...results)

/** Runs the reporter over `tests` after a run that ended `status`: its override, what it logged and its summary. */
function report(tests, {status = 'passed', affected = true} = {}) {
  const lines = []
  const summaryPath = join(mkdtempSync(join(tmpdir(), 'webkit-wasm-')), 'summary.md')
  const reporter = new WebKitWasmReporter({affected, summaryPath, log: line => lines.push(line)})
  reporter.onBegin({}, {allTests: () => tests})
  return reporter.onEnd({status}).then(override => ({override, lines, summary: readFileSync(summaryPath, {flag: 'a+', encoding: 'utf8'})}))
}

// As #383 saw it: a wrong result, not a crash.
const wrong = 'Error: expect(\u001b[31mreceived\u001b[39m).toBeCloseTo(expected)\n\nExpected: 0.5\nReceived: 0.0625'
const timedOut = attempt('timedOut', 'Test timeout of 120000ms exceeded.')

test('in WebKit on Apple silicon, a test that fails and then passes on its retry is flaky-passed, whatever its error', () => {
  assert.equal(retryVerdict(inWebKit('wrong', attempt('failed', wrong), attempt('passed')), true), 'flaky-passed')
  assert.equal(retryVerdict(inWebKit('garbled', attempt('failed', 'invalid rules file:'), attempt('passed')), true), 'flaky-passed')
  assert.equal(retryVerdict(inWebKit('steady', attempt('passed')), true), 'passed')
})

test('a timeout, a failed retry or a retry anywhere else is red', () => {
  assert.equal(retryVerdict(inWebKit('hung', timedOut, attempt('passed')), true), 'red')
  assert.equal(retryVerdict(inWebKit('interrupted', attempt('interrupted'), attempt('passed')), true), 'red')
  assert.equal(retryVerdict(inWebKit('twice', attempt('failed', wrong), attempt('failed', wrong)), true), 'red')
  // Not darwin on arm64: strict.
  assert.equal(retryVerdict(inWebKit('linux', attempt('failed', wrong), attempt('passed')), false), 'red')
  assert.equal(retryVerdict(testIn('chromium', 'chromium', attempt('failed', wrong), attempt('passed')), true), 'red')
})

test('the reporter lists accepted retries in the job summary and fails the run for any other', async () => {
  const accepted = await report([inWebKit('wrong', attempt('failed', wrong), attempt('passed')), inWebKit('steady', attempt('passed'))])
  assert.equal(accepted.override, undefined)
  assert.match(
    accepted.summary,
    /webkit-desktop › file-packing\.spec\.ts › wrong: Error: expect\(received\)\.toBeCloseTo\(expected\)\n {4}\n {4}Expected: 0\.5/u,
  )
  assert.match(accepted.lines[0], /^Passed on a retry/u)

  const rejected = await report([
    inWebKit('wrong', attempt('failed', wrong), attempt('passed')),
    inWebKit('hung', timedOut, attempt('passed')),
  ])
  assert.deepEqual(rejected.override, {status: 'failed'})
  assert.match(rejected.lines[1], /› hung: Test timeout of 120000ms exceeded\.$/mu)
  assert.doesNotMatch(rejected.lines[1], /› wrong:/u)

  // Elsewhere no retry is accepted, and a run that failed already keeps its own status.
  assert.deepEqual((await report([inWebKit('wrong', attempt('failed', wrong), attempt('passed'))], {affected: false})).override, {
    status: 'failed',
  })
  assert.equal((await report([inWebKit('hung', timedOut, attempt('passed'))], {status: 'failed'})).override, undefined)
})
