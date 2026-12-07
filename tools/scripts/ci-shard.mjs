#!/usr/bin/env node
// Writes one CI shard of a workspace's Playwright suite as a --test-list, its tests dealt in turn between the shards
// rather than Playwright's --shard's contiguous runs (tools/cli/src/lib/ci-shard.ts says why). The browser action runs
// it for each shard of the renderer harness, before the suite:
//
//   node tools/scripts/ci-shard.mjs <workspace> <current/total> <list file> [playwright options, such as --project=x]
//
// The options choose the tests to deal, as they would for the run. It then lists the tests the file selects and fails
// unless they are the shard's, so no test Playwright reads differently from its title drops out of the run unseen.
import {execFileSync} from 'node:child_process'
import {writeFileSync} from 'node:fs'
import {resolve} from 'node:path'
import {interleave, listedTests, parseShard, testList, testListLine} from '../cli/src/lib/ci-shard.ts'

const [workspace, shard, file, ...options] = process.argv.slice(2)
if (!workspace || !shard || !file) {
  console.error('Usage: node tools/scripts/ci-shard.mjs <workspace> <current/total> <list file> [playwright options]')
  process.exit(2)
}
const list = resolve(file)

/** The tests Playwright lists in the workspace with the options and `extra`. */
const listed = (...extra) =>
  listedTests(
    JSON.parse(
      execFileSync('npx', ['--no-install', 'playwright', 'test', '--list', '--reporter=json', ...options, ...extra], {
        cwd: workspace,
        encoding: 'utf8',
        maxBuffer: 256 * 1024 * 1024,
        stdio: ['ignore', 'pipe', 'inherit'],
      }),
    ),
  )

const all = listed()
const mine = interleave(all, parseShard(shard))
const lines = mine.map(testListLine)
writeFileSync(list, `# Shard ${shard} of ${workspace}: ${lines.length} of ${all.length} tests\n${testList(mine).join('\n')}\n`)

const selected = lines.length ? listed(`--test-list=${list}`).map(testListLine) : []
const expected = new Set(lines)
const got = new Set(selected)
const missing = lines.filter(line => !got.has(line))
const extra = selected.filter(line => !expected.has(line))
if (missing.length || extra.length) {
  console.error(`The test list for shard ${shard} selects other tests than its own.`)
  for (const line of missing) console.error(`  missing: ${line}`)
  for (const line of extra) console.error(`  extra: ${line}`)
  process.exit(1)
}
console.log(`Shard ${shard} of ${workspace}: ${lines.length} of ${all.length} tests, dealt in turn (${list})`)
