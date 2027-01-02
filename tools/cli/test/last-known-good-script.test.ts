import assert from 'node:assert/strict'
import {spawnSync} from 'node:child_process'
import {chmodSync, mkdtempSync, readFileSync, rmSync, writeFileSync} from 'node:fs'
import {tmpdir} from 'node:os'
import {join} from 'node:path'
import test from 'node:test'
import {fileURLToPath} from 'node:url'

// The fake gh is an extensionless Node launcher found through a POSIX PATH, which Windows can't run.
const posixOnly = {skip: process.platform === 'win32' ? 'the fake gh is a POSIX launcher' : false}

const script = fileURLToPath(new URL('../../scripts/last-known-good.mjs', import.meta.url))
const repo = 'owner/repo'
const commit = 'c'.repeat(40)
const current = 'b'.repeat(40)

/** What the fake `gh` answers: the commit's comparison with main and with the branch, and where the branch is. */
interface World {
  onMain: string
  branch?: string
  ahead?: string
}

/**
 * A fake `gh` on PATH that answers the API calls the script makes from `world`, with one green nightly of the commit,
 * and records every call. Returns what to run the script with and how to read the calls back.
 */
function fakeGh(world: World) {
  const directory = mkdtempSync(join(tmpdir(), 'last-known-good-'))
  const log = join(directory, 'calls.jsonl')
  writeFileSync(join(directory, 'world.json'), JSON.stringify(world))
  writeFileSync(
    join(directory, 'gh'),
    `#!/usr/bin/env node
const {appendFileSync, readFileSync} = require('node:fs')
const args = process.argv.slice(2)
appendFileSync(${JSON.stringify(log)}, JSON.stringify(args) + '\\n')
const world = JSON.parse(readFileSync(${JSON.stringify(join(directory, 'world.json'))}, 'utf8'))
const path = args.find(arg => arg.startsWith('repos/')) ?? ''
const out = value => process.stdout.write(JSON.stringify(value) + '\\n')
if (path.includes('/actions/workflows/ci.yml/runs')) out({id: 1, event: 'schedule', status: 'completed'})
else if (path.includes('/actions/runs/1/jobs')) out({name: 'changes', conclusion: 'success'})
else if (path.includes('/compare/main...')) out({status: world.onMain})
else if (path.endsWith('/git/ref/heads/last-known-good')) {
  if (world.branch) out({object: {sha: world.branch}})
  else {
    // --include prints the response's status line first, which the script reads; gh's own words it never does.
    if (args.includes('--include')) process.stdout.write('HTTP/2.0 404 Not Found\\r\\n\\r\\n{"message":"Not Found"}')
    process.stderr.write('gh: Not Found (HTTP 404)')
    process.exit(1)
  }
} else if (path.includes('/compare/')) out({status: world.ahead})
else if (args.includes('POST') || args.includes('PATCH')) out({})
else { process.stderr.write('unexpected: ' + args.join(' ')); process.exit(1) }
`,
  )
  chmodSync(join(directory, 'gh'), 0o755)
  const run = (env: Record<string, string> = {}) =>
    spawnSync(process.execPath, [script], {
      encoding: 'utf8',
      env: {PATH: `${directory}:${process.env.PATH ?? ''}`, GITHUB_REPOSITORY: repo, HEAD_SHA: commit, ...env},
    })
  const writes = () =>
    readFileSync(log, 'utf8')
      .split('\n')
      .filter(Boolean)
      .map((line): unknown => JSON.parse(line))
      .filter((args): args is string[] => Array.isArray(args) && args.includes('-X'))
  return {run, writes, cleanup: () => rmSync(directory, {recursive: true, force: true})}
}

test('the first known good nightly creates the branch at its commit, when a maintainer moves it', posixOnly, t => {
  const gh = fakeGh({onMain: 'identical'})
  t.after(gh.cleanup)
  const result = gh.run({MOVE: '1'})
  assert.equal(result.status, 0, result.stderr)
  assert.deepEqual(gh.writes(), [
    ['api', '-X', 'POST', `repos/${repo}/git/refs`, '-f', 'ref=refs/heads/last-known-good', '-f', `sha=${commit}`],
  ])
})

test('a known good commit ahead of the branch fast-forwards it, with force off, when a maintainer moves it', posixOnly, t => {
  const gh = fakeGh({onMain: 'behind', branch: current, ahead: 'ahead'})
  t.after(gh.cleanup)
  const result = gh.run({MOVE: '1'})
  assert.equal(result.status, 0, result.stderr)
  // -F sends force as the boolean false, not the string "false".
  assert.deepEqual(gh.writes(), [
    ['api', '-X', 'PATCH', `repos/${repo}/git/refs/heads/last-known-good`, '-f', `sha=${commit}`, '-F', 'force=false'],
  ])
})

test('the branch stays put for a commit off main, behind or beside it, and the nightly only prints the move', posixOnly, t => {
  for (const world of [
    {onMain: 'ahead'},
    {onMain: 'diverged'},
    {onMain: 'behind', branch: current, ahead: 'behind'},
    {onMain: 'behind', branch: current, ahead: 'diverged'},
  ]) {
    const gh = fakeGh(world)
    t.after(gh.cleanup)
    const result = gh.run({MOVE: '1'})
    assert.equal(result.status, 0, result.stderr)
    assert.deepEqual(gh.writes(), [], JSON.stringify(world))
  }
  // Without MOVE, as the nightly workflow runs it: nothing is written, and the summary gives the command that moves it.
  const nightly = fakeGh({onMain: 'behind', branch: current, ahead: 'ahead'})
  t.after(nightly.cleanup)
  const result = nightly.run()
  assert.equal(result.status, 0, result.stderr)
  assert.match(result.stdout, /\x60last-known-good\x60 can fast-forward at c{12}/u)
  assert.ok(result.stdout.includes(`MOVE=1 GITHUB_REPOSITORY=${repo} HEAD_SHA=${commit} node tools/scripts/last-known-good.mjs`))
  assert.deepEqual(nightly.writes(), [])
  // Only MOVE=1 writes.
  const zero = fakeGh({onMain: 'identical'})
  t.after(zero.cleanup)
  assert.equal(zero.run({MOVE: '0'}).status, 0)
  assert.deepEqual(zero.writes(), [])
})
