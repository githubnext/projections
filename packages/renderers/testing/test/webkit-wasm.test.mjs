import assert from 'node:assert/strict'
import {test} from 'node:test'
import WebKitWasmReporter, {webkitWasmFailure} from '../dist/playwright/webkit-wasm.js'

const attempt = (status, ...messages) => ({status, errors: messages.map(message => ({message}))})
const testCase = (title, outcome, ...results) => ({
  titlePath: () => ['', 'webkit-desktop', 'diff.spec.ts', title],
  outcome: () => outcome,
  results,
})

/** Runs the reporter over `tests` after a run that ended `status`, returning its override and what it logged. */
async function report(tests, status = 'passed') {
  const lines = []
  const reporter = new WebKitWasmReporter({log: line => lines.push(line)})
  reporter.onBegin({}, {allTests: () => tests})
  return {override: await reporter.onEnd({status}), lines}
}

const crashed = 'Error: page.evaluate: Target page, context or browser has been closed'
const trapped =
  "Error: page.evaluate: ComparisonError: The comparator file x.comparator.yaml is invalid: comparator trapped: Out of bounds memory access (evaluating 'compare(...write(request.input))')"
const engine = 'Error: page.evaluate: ComparisonError: produced an invalid comparison: Engine worker failed: Wasm engine execution failed'

test("a failed attempt is WebKit's Wasm crash only when it failed with one of its symptoms", () => {
  assert.equal(webkitWasmFailure(attempt('failed', crashed)), true)
  assert.equal(webkitWasmFailure(attempt('failed', trapped)), true)
  assert.equal(webkitWasmFailure(attempt('failed', engine)), true)
  // The symptom can be in the call log of an assertion that was waiting when the page went away.
  assert.equal(
    webkitWasmFailure(attempt('failed', `expect(locator).toHaveAttribute(expected) failed\n\nCall log:\n  - ${crashed.slice(22)}`)),
    true,
  )
  assert.equal(webkitWasmFailure(attempt('failed', 'expect(received).toBe(expected)')), false)
  // An assertion that failed before the page went away is not explained by the crash.
  assert.equal(webkitWasmFailure(attempt('failed', 'expect(received).toBe(expected)', crashed)), false)
  assert.equal(webkitWasmFailure(attempt('failed')), false)
  // A timeout closes the page too, but a hang is not this crash.
  assert.equal(webkitWasmFailure(attempt('timedOut', 'Test timeout of 120000ms exceeded.', crashed)), false)
})

test('a test that passed on its retry after the crash leaves the run as it was', async () => {
  const {override, lines} = await report([
    testCase('crashed', 'flaky', attempt('failed', crashed), attempt('passed')),
    testCase('trapped', 'flaky', attempt('failed', trapped), attempt('passed')),
    testCase('steady', 'expected', attempt('passed')),
  ])
  assert.equal(override, undefined)
  assert.deepEqual(lines, [])
})

test('a test that passed on its retry after failing another way fails the run, by name', async () => {
  const {override, lines} = await report([
    testCase('crashed', 'flaky', attempt('failed', crashed), attempt('passed')),
    testCase('assertion', 'flaky', attempt('failed', 'expect(received).toBe(expected)\n\nExpected: 2'), attempt('passed')),
    testCase('hung', 'flaky', attempt('timedOut', 'Test timeout of 120000ms exceeded.', crashed), attempt('passed')),
  ])
  assert.deepEqual(override, {status: 'failed'})
  assert.equal(lines.length, 1)
  assert.match(lines[0], /webkit-desktop › diff\.spec\.ts › assertion: expect\(received\)\.toBe\(expected\)$/mu)
  assert.match(lines[0], /webkit-desktop › diff\.spec\.ts › hung: Test timeout of 120000ms exceeded\.$/mu)
  assert.doesNotMatch(lines[0], /› crashed:/u)
  // A run that failed already keeps its own status.
  const failed = await report([testCase('assertion', 'flaky', attempt('failed', 'nope'), attempt('passed'))], 'failed')
  assert.equal(failed.override, undefined)
})
