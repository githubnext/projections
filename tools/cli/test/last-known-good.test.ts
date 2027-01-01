import assert from 'node:assert/strict'
import test from 'node:test'
import {blockingJobs, branchMove, commitVerdict, type CommitRun, type RunJob} from '../src/lib/last-known-good.ts'

const green: RunJob[] = [
  {name: 'changes', conclusion: 'success'},
  {name: 'public-product (ubuntu-latest, Rust)', conclusion: 'success'},
  {name: 'mutants-diff (1)', conclusion: 'skipped'},
  {name: 'ci-ok', conclusion: 'success'},
]
const run = (id: number, event: string, jobs: RunJob[], status = 'completed', full = event !== 'push'): CommitRun => ({
  id,
  event,
  status,
  full,
  jobs,
})

test('a run is green when every job passed or was skipped, apart from the summaries and the report-only jobs', () => {
  assert.deepEqual(blockingJobs(green), [])
  // advisories fails ci-ok, but says nothing about the commit's own code (decision 0227).
  assert.deepEqual(
    blockingJobs([
      ...green,
      {name: 'advisories', conclusion: 'failure'},
      {name: 'ci-ok', conclusion: 'failure'},
      {name: 'renderer-coverage', conclusion: 'failure'},
    ]),
    [],
  )
  assert.deepEqual(blockingJobs([...green, {name: 'windows (0)', conclusion: 'cancelled'}]), ['windows (0)'])
  // A plan that was skipped or is missing leaves every other job skipped, which proves nothing.
  assert.deepEqual(blockingJobs([{name: 'changes', conclusion: 'skipped'}]), ['changes'])
  assert.deepEqual(blockingJobs([{name: 'quick', conclusion: 'success'}]), ['changes'])
})

test('a commit is known good once a full run passed and no run of it failed in any attempt', () => {
  assert.equal(commitVerdict([run(1, 'schedule', green)]).good, true)
  // A job that failed and then passed on a re-run is still a failure (AGENTS.md: a failing check is evidence).
  const rerun = commitVerdict([
    run(1, 'schedule', [...green, {name: 'windows (0)', conclusion: 'failure'}, {name: 'windows (0)', conclusion: 'success'}]),
  ])
  assert.equal(rerun.good, false)
  assert.deepEqual(rerun.failed, [{id: 1, event: 'schedule', jobs: ['windows (0)']}])
  // A failed push run counts against the commit, though only full runs can make it good.
  assert.equal(commitVerdict([run(1, 'schedule', green), run(2, 'push', [...green, {name: 'quick', conclusion: 'failure'}])]).good, false)
  assert.match(commitVerdict([run(2, 'push', green)]).reason ?? '', /no full run of it has finished green/u)
  // A run still in progress counts neither way.
  assert.equal(
    commitVerdict([run(1, 'workflow_dispatch', green), run(2, 'schedule', [{name: 'changes', conclusion: null}], 'in_progress')]).good,
    true,
  )
})

test('the branch is created once, then only fast-forwards', () => {
  assert.deepEqual(branchMove('b', undefined, undefined), {action: 'create'})
  assert.deepEqual(branchMove('b', 'a', 'ahead'), {action: 'forward', from: 'a'})
  assert.equal(branchMove('b', 'b', undefined).action, 'none')
  assert.equal(branchMove('a', 'b', 'behind').action, 'none')
  assert.equal(branchMove('c', 'b', 'diverged').action, 'none')
})
