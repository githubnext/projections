import assert from 'node:assert/strict'
import {chmodSync, mkdtempSync, readFileSync, rmSync, writeFileSync} from 'node:fs'
import {tmpdir} from 'node:os'
import {join} from 'node:path'
import test from 'node:test'
import {commitVerdict} from '../src/lib/last-known-good.ts'
import {ghCommitRuns} from '../src/lib/last-known-good-github.ts'

// The fake gh is an extensionless Node launcher found through a POSIX PATH, which Windows can't run.
const posixOnly = {skip: process.platform === 'win32' ? 'the fake gh is a POSIX launcher' : false}

const commit = 'c'.repeat(40)

/**
 * A fake `gh` on PATH for one commit's runs: a nightly whose first attempt failed `windows (0)` and whose re-run passed
 * (listed only when every attempt is asked for), a version bump's push whose plan ran everything, a smoke push, and a
 * pull request's run. It prints what `--jq` would, and records every call.
 */
function fakeGh(t: {after: (fn: () => void) => void}) {
  const directory = mkdtempSync(join(tmpdir(), 'last-known-good-github-'))
  t.after(() => rmSync(directory, {recursive: true, force: true}))
  const log = join(directory, 'calls.jsonl')
  writeFileSync(
    join(directory, 'gh'),
    `#!/usr/bin/env node
const {appendFileSync, writeFileSync} = require('node:fs')
const {join} = require('node:path')
const args = process.argv.slice(2)
appendFileSync(${JSON.stringify(log)}, JSON.stringify(args) + '\\n')
const out = value => process.stdout.write(JSON.stringify(value) + '\\n')
const path = args.find(arg => arg.startsWith('repos/')) ?? ''
const green = [{name: 'changes', conclusion: 'success'}, {name: 'windows (0)', conclusion: 'success'}]
if (path.includes('/actions/workflows/ci.yml/runs')) {
  out({id: 1, event: 'schedule', status: 'completed'})
  out({id: 2, event: 'push', status: 'completed'})
  out({id: 3, event: 'push', status: 'completed'})
  out({id: 4, event: 'pull_request', status: 'completed'})
} else if (path.includes('/actions/runs/1/jobs')) {
  // The re-run's jobs, and the first attempt's failure only when every attempt is listed.
  if (path.includes('filter=all')) out({name: 'windows (0)', conclusion: 'failure'})
  for (const job of green) out(job)
} else if (path.includes('/actions/runs/')) {
  for (const job of green) out(job)
} else if (args[0] === 'run' && args[1] === 'download') {
  const dir = args[args.indexOf('--dir') + 1]
  const full = args[2] === '2' ? ['a push that changes the root Cargo.toml'] : []
  writeFileSync(join(dir, 'ci-plan.json'), JSON.stringify({plan: {full}}))
} else {
  process.stderr.write('unexpected: ' + args.join(' '))
  process.exit(1)
}
`,
  )
  chmodSync(join(directory, 'gh'), 0o755)
  const path = process.env.PATH
  process.env.PATH = `${directory}:${path ?? ''}`
  t.after(() => {
    process.env.PATH = path
  })
  const calls = () =>
    readFileSync(log, 'utf8')
      .split('\n')
      .filter(Boolean)
      .map((line): unknown => JSON.parse(line))
      .filter((args): args is string[] => Array.isArray(args))
  return {calls}
}

test("a commit's runs are read with every attempt's jobs, so a failed first attempt counts", posixOnly, t => {
  const {calls} = fakeGh(t)
  const runs = ghCommitRuns('owner/repo', commit)
  const nightly = runs.find(run => run.id === 1)
  assert.deepEqual(
    nightly?.jobs.map(job => `${job.name}: ${job.conclusion ?? 'running'}`),
    ['windows (0): failure', 'changes: success', 'windows (0): success'],
  )
  assert.ok(calls().some(args => args.some(arg => arg.includes('/actions/runs/1/jobs?filter=all'))))
  assert.equal(commitVerdict(runs).good, false)
})

test("a push is a full run only when its ci-plan artifact ran everything, and pull requests' runs don't count", posixOnly, t => {
  fakeGh(t)
  const runs = ghCommitRuns('owner/repo', commit)
  assert.deepEqual(
    runs.map(run => [run.id, run.event, run.full]),
    [
      [1, 'schedule', true],
      [2, 'push', true],
      [3, 'push', false],
    ],
  )
})
