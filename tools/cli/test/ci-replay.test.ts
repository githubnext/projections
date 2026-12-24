import assert from 'node:assert/strict'
import {mkdirSync, mkdtempSync, rmSync, writeFileSync} from 'node:fs'
import {tmpdir} from 'node:os'
import {join} from 'node:path'
import {fileURLToPath} from 'node:url'
import test from 'node:test'
import {loadCiRules} from '../src/lib/ci-rules.ts'
import {checkoutPlanner, loadPlanner, mergedCommits, replay} from '../src/lib/ci-replay.ts'
import {price, PRICES} from '../src/lib/ci-price.ts'
import {git} from '../src/lib/repo.ts'

const root = fileURLToPath(new URL('../../../', import.meta.url))
const lib = join(root, 'tools/cli/src/lib')
// CI checks out one commit; the history test needs a few.
const shallow = git(root, ['rev-parse', '--is-shallow-repository']) === 'true'

test('a replay finds what a rules change runs differently, by check, and prices it', async () => {
  const rules = loadCiRules(root)
  const changed = structuredClone(rules)
  delete changed.browser.suites['packages/renderers/harness']?.narrow
  const directory = mkdtempSync(join(tmpdir(), 'ci-replay-test-'))
  try {
    mkdirSync(join(directory, '.github'))
    writeFileSync(join(directory, '.github/ci-rules.json'), JSON.stringify(changed))
    const before = await loadPlanner(root, lib, root)
    const after = await loadPlanner(root, lib, directory)
    // A workflow with no browser-macos-build (here, none) builds in each macOS shard.
    assert.deepEqual([before.macosBuild, after.macosBuild], ['shared', 'per shard'])
    const result = replay(before, after, [], ['packages/renderers/database/src/styles.css', 'README.md'], root)
    assert.equal(result.files?.changed, 1)
    const [kind] = result.files.kinds
    assert.deepEqual(kind?.examples, ['packages/renderers/database/src/styles.css'])
    assert.ok(kind.added.includes('browser (packages/renderers/harness, chromium-desktop, 7/7)'))
    assert.ok(kind.removed.includes('browser (packages/renderers/harness, chromium-desktop (database))'))
    assert.ok(result.files.minutes > 100)
    assert.deepEqual(result.unpriced, [])
  } finally {
    rmSync(directory, {recursive: true, force: true})
  }
})

test('the planner archived at a ref loads, with what its modules import from outside lib/', async () => {
  const checkout = checkoutPlanner(root, 'HEAD')
  try {
    const planner = await loadPlanner(root, join(checkout.directory, 'tools/cli/src/lib'), checkout.directory)
    assert.equal(typeof planner.plan, 'function')
    // Its workflow comes with it, which says how it builds for the macOS shards.
    assert.equal(planner.macosBuild, 'shared')
  } finally {
    checkout.remove()
  }
})

test('the planner at a ref replays its own history unchanged', {skip: shallow && 'a shallow clone has no history'}, async () => {
  const checkout = checkoutPlanner(root, 'HEAD')
  try {
    const planner = await loadPlanner(root, join(checkout.directory, 'tools/cli/src/lib'), checkout.directory)
    const commits = mergedCommits(root, 'HEAD', 3)
    assert.equal(commits.length, 3)
    const result = replay(planner, planner, commits, undefined, root)
    assert.deepEqual(result.commits.differences, [])
    assert.equal(result.commits.before.minutes, result.commits.after.minutes)
  } finally {
    checkout.remove()
  }
})

test('browser (rest) is priced by the suites it runs; sharded workflow jobs by their runners', () => {
  const rest = (suites: string[]) => price([{check: 'browser (rest)', job: 'browser', suites}]).minutes
  assert.equal(rest([]), PRICES.rest.setup)
  assert.equal(rest(['packages/cli', 'examples/renderers/minimal']), PRICES.rest.setup + 3.2 + 0.25)
  const mutants = price(
    Array.from({length: 6}, (_, shard) => ({check: `mutants-diff (${shard})`, job: 'mutants-diff', shard: String(shard)})),
  )
  assert.equal(mutants.runners, 6)
  assert.equal(Math.round(mutants.minutes * 10), 126)
  assert.deepEqual(price([{check: 'nothing known', job: 'x'}]).unpriced, ['nothing known'])
  // A harness shard is its build and its share of the project's tests: more shards cost only their builds.
  const harness = (shards: number) =>
    price(
      Array.from({length: shards}, (_, index) => ({
        check: `browser (packages/renderers/harness, chromium-desktop, ${index + 1}/${shards})`,
        job: 'browser',
        project: 'chromium-desktop',
        shard: `${index + 1}/${shards}`,
      })),
    ).minutes
  assert.equal(Math.round(harness(7) - harness(4)), 3 * 14)
  // The macOS shards build once between them: one more runner, and its minutes, whatever the shard count. A workflow
  // from before builds in each shard: no more runners, and each shard at its old price.
  const shards = ['1/2', '2/2'].map(shard => ({
    check: `browser-macos (packages/renderers/harness, webkit-desktop, ${shard})`,
    job: 'browser-macos',
    shard,
  }))
  const shared = price(shards, 'shared')
  assert.deepEqual([shared.runners, shared.macos], [3, 2 * PRICES.macos.full + PRICES.macos.build])
  const perShard = price(shards, 'per shard')
  assert.deepEqual([perShard.runners, perShard.macos], [2, 2 * PRICES.macos.perShard.full])
  // The build is a check of its own, so a replay across the change sees it.
  assert.deepEqual(
    shared.checks.filter(check => !perShard.checks.includes(check)),
    [JSON.stringify({check: 'browser-macos-build', job: 'browser-macos-build'})],
  )
  // A project in one job has no shard in its name, and runs all of the project's tests.
  const whole = price([
    {check: 'browser (packages/renderers/harness, chromium-desktop)', job: 'browser', project: 'chromium-desktop', shard: ''},
  ])
  assert.equal(whole.minutes, PRICES.harness.setup + 138)
  assert.deepEqual(whole.unpriced, [])
  // A suite with no measured time in rest is named, not silently free.
  assert.deepEqual(price([{check: 'browser (rest)', job: 'browser', suites: ['packages/host/core']}]).unpriced, [
    'browser (rest): packages/host/core',
  ])
  // The order of an execution's keys doesn't make it a different check.
  assert.deepEqual(
    price([{check: 'p (x)', job: 'p', with: {os: 'a', part: 'b'}}]).checks,
    price([{job: 'p', with: {part: 'b', os: 'a'}, check: 'p (x)'}]).checks,
  )
})

test('Linux browser jobs that test one shared build cost less each, and the build is a check of its own', async () => {
  const shard = {
    check: 'browser (packages/host/core, 1/2)',
    job: 'browser',
    suites: ['packages/host/core'],
    shard: '1/2',
    browsers: 'chromium',
  }
  const own = price([shard], 'shared', 'per shard')
  const shared = price([shard], 'shared', 'shared')
  assert.equal(shared.minutes, own.minutes - PRICES.linux.saved + PRICES.linux.build)
  assert.equal(shared.runners, 2)
  assert.ok(shared.checks.some(check => check.includes('"browser-build"')))
  // No Linux browser job, no build; and this checkout's workflow shares it.
  assert.equal(price([{check: 'docs', job: 'docs'}], 'shared', 'shared').runners, 1)
  assert.equal((await loadPlanner(root, lib, root)).linuxBuild, 'shared')
})
