import assert from 'node:assert/strict'
import test from 'node:test'
import {check, triggers} from './check-workflow-triggers.mjs'

test("a workflow's triggers are read from each form `on` takes", () => {
  assert.deepEqual(triggers({on: 'pull_request_target'}), ['pull_request_target'])
  assert.deepEqual(triggers({on: ['push', 'workflow_run']}), ['push', 'workflow_run'])
  assert.deepEqual(triggers({on: {schedule: [{cron: '0 * * * *'}], pull_request_target: {types: ['closed']}}}), [
    'schedule',
    'pull_request_target',
  ])
  assert.deepEqual(triggers({jobs: {}}), [])
})

test('a privileged trigger fails unless listed with a reason, and an entry that matches nothing fails', () => {
  const workflows = [
    {file: '.github/workflows/a.yml', source: 'on:\n  pull_request_target:\n    types: [closed]\n'},
    {file: '.github/workflows/b.yml', source: 'on: [workflow_run]\n'},
    {file: '.github/workflows/c.yml', source: 'on:\n  schedule:\n    - cron: "0 * * * *"\n  pull_request:\n'},
  ]
  const allowed = [
    {workflow: '.github/workflows/b.yml', trigger: 'workflow_run', reason: 'Comments on pull requests from forks.'},
    {workflow: '.github/workflows/c.yml', trigger: 'workflow_run', reason: 'It used to.'},
    {workflow: '.github/workflows/b.yml', trigger: 'workflow_run', reason: ' '},
  ]
  assert.deepEqual(check(workflows, allowed), {
    unlisted: [{file: '.github/workflows/a.yml', trigger: 'pull_request_target'}],
    stale: [allowed[1]],
    unexplained: [allowed[2]],
  })
  assert.deepEqual(check(workflows.slice(1), allowed.slice(0, 1)), {unlisted: [], stale: [], unexplained: []})
})
