import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import test from 'node:test'
import {misses, savedPlan} from '../src/lib/ci-miss.ts'

const plan = {
  gated: ['public-product', 'windows', 'mutants-diff', 'browser', 'browser-macos'],
  checks: ['public-product (ubuntu-latest, Rust)', 'mutants-diff', 'browser (packages/renderers/harness, chromium-desktop (database))'],
}

test('a job the plan skipped is a likely miss when it passed on the parent commit', () => {
  const parent = {windows: 'success', 'browser (packages/host/core, 1/3)': 'failure'}
  assert.deepEqual(
    misses({
      failed: [
        'windows',
        'browser (packages/host/core, 1/3)',
        'browser (packages/renderers/harness, webkit-desktop, 1/4)',
        'public-product (ubuntu-latest, Rust)',
        'mutants-diff (3)',
        'dollarlint',
      ],
      plan,
      parent,
    }),
    [
      {job: 'windows', verdict: 'likely miss'},
      {job: 'browser (packages/host/core, 1/3)', verdict: 'failing before'},
      {job: 'browser (packages/renderers/harness, webkit-desktop, 1/4)', verdict: 'skipped, no baseline'},
      {job: 'public-product (ubuntu-latest, Rust)', verdict: 'ran on the pull request'},
      {job: 'mutants-diff (3)', verdict: 'ran on the pull request'},
      {job: 'dollarlint', verdict: 'not gated'},
    ],
  )
  assert.deepEqual(misses({failed: ['windows']}), [{job: 'windows', verdict: 'no plan'}])
  // Only a failure on the parent says the job was already broken; a skipped or cancelled one says nothing.
  for (const conclusion of ['skipped', 'cancelled']) {
    assert.deepEqual(misses({failed: ['windows'], plan, parent: {windows: conclusion}}), [
      {job: 'windows', verdict: 'skipped, no baseline'},
    ])
  }
  assert.deepEqual(misses({failed: ['windows'], plan, parent: {windows: 'timed_out'}}), [{job: 'windows', verdict: 'failing before'}])
})

test('the miss detector runs on pushes to main after every other job, and never fails the run', () => {
  const workflow = readFileSync(new URL('../../../.github/workflows/ci.yml', import.meta.url), 'utf8')
  const job = /^ {2}ci-miss:\n([\s\S]*?)\n {2}\S/mu.exec(workflow)?.[1] ?? ''
  assert.match(job, /if: always\(\) && github\.event_name == 'push'/u)
  assert.match(job, /continue-on-error: true/u)
  // After ci-ok, which needs every other job and always runs.
  assert.match(job, /^ {4}needs: ci-ok$/mu)
  assert.match(workflow, /^ {2}ci-ok:\n {4}if: always\(\)$/mu)
})

test("the macOS shards' one build is gated, and ran whenever a shard did", () => {
  const saved = (checks: string[]) => savedPlan({plan: {jobs: {windows: true}}, checks: checks.map(check => ({check}))})
  const parent = {'browser-macos-build': 'success'}
  const withShards = saved(['browser-macos (packages/renderers/harness, webkit-desktop, 1/7)'])
  const without = saved(['windows'])
  assert.ok(without.gated.includes('browser-macos-build'))
  assert.deepEqual(misses({failed: ['browser-macos-build'], plan: withShards, parent}), [
    {job: 'browser-macos-build', verdict: 'ran on the pull request'},
  ])
  assert.deepEqual(misses({failed: ['browser-macos-build'], plan: without, parent}), [{job: 'browser-macos-build', verdict: 'likely miss'}])
})

test("the Linux browser jobs' one build is gated, and ran whenever a Linux browser job did", () => {
  const saved = (checks: string[]) => savedPlan({plan: {jobs: {windows: true}}, checks: checks.map(check => ({check}))})
  const parent = {'browser-build': 'success'}
  assert.deepEqual(misses({failed: ['browser-build'], plan: saved(['browser (rest)']), parent}), [
    {job: 'browser-build', verdict: 'ran on the pull request'},
  ])
  assert.deepEqual(misses({failed: ['browser-build'], plan: saved(['windows']), parent}), [{job: 'browser-build', verdict: 'likely miss'}])
})
