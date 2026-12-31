#!/usr/bin/env node
// Moves the `last-known-good` branch (docs/maintainers/last-known-good.md) to the commit of a nightly full run of the
// Projections workflow once that commit is known good (tools/cli/src/lib/last-known-good.ts decides). It creates the
// branch on the first good commit, only ever fast-forwards it after that, and leaves it where it is otherwise. It
// reads runs and refs through the GitHub API with `gh` and never checks a commit out: GH_TOKEN, GITHUB_REPOSITORY,
// HEAD_SHA (the nightly run's commit), and GITHUB_STEP_SUMMARY for the report. DRY_RUN=1 says what it would do and
// writes nothing.
import {spawnSync} from 'node:child_process'
import {appendFileSync} from 'node:fs'
import {branchMove, commitVerdict} from '../cli/src/lib/last-known-good.ts'
import {ghCommitRuns} from '../cli/src/lib/last-known-good-github.ts'

const {GITHUB_REPOSITORY: repo, HEAD_SHA: sha, GITHUB_STEP_SUMMARY: summary, DRY_RUN: dryRun} = process.env
const branch = 'last-known-good'
if (!repo || !sha) throw new Error('GITHUB_REPOSITORY and HEAD_SHA are required')

/** Runs `gh api`, returning its parsed output, or undefined for a 404 when `missingOk`. */
function api(args, {missingOk = false} = {}) {
  // Compare responses carry every changed file's patch: callers filter them to the status with --jq.
  const result = spawnSync('gh', ['api', ...args], {encoding: 'utf8', maxBuffer: 1 << 26})
  if (result.status === 0) return result.stdout.trim() ? JSON.parse(result.stdout) : undefined
  if (missingOk && /HTTP 404|Not Found/u.test(result.stderr)) return undefined
  throw new Error(`gh api ${args.join(' ')}: ${result.stderr.trim()}`)
}

const report = []
const say = line => {
  report.push(line)
  console.log(line)
}

const short = sha.slice(0, 12)
const verdict = commitVerdict(ghCommitRuns(repo, sha))
if (!verdict.good) {
  say(`\`${branch}\` stays where it is: ${short} isn't known good, ${verdict.reason}.`)
} else {
  const onMain = api([`repos/${repo}/compare/main...${sha}`, '--jq', '{status}']).status
  if (!['behind', 'identical'].includes(onMain)) {
    say(`\`${branch}\` stays where it is: ${short} isn't on \`main\` (${onMain}).`)
  } else {
    const current = api([`repos/${repo}/git/ref/heads/${branch}`], {missingOk: true})?.object?.sha
    const comparison =
      current === undefined || current === sha ? undefined : api([`repos/${repo}/compare/${current}...${sha}`, '--jq', '{status}']).status
    const move = branchMove(sha, current, comparison)
    if (dryRun && move.action !== 'none') {
      say(
        `Would ${move.action === 'create' ? 'create' : 'fast-forward'} \`${branch}\` at ${short} (dry run): full runs ${verdict.passed.join(', ')} passed.`,
      )
    } else if (move.action === 'create') {
      api(['-X', 'POST', `repos/${repo}/git/refs`, '-f', `ref=refs/heads/${branch}`, '-f', `sha=${sha}`])
      say(`Created \`${branch}\` at ${short}: full runs ${verdict.passed.join(', ')} passed and none failed.`)
    } else if (move.action === 'forward') {
      // force=false: GitHub refuses anything but a fast-forward.
      api(['-X', 'PATCH', `repos/${repo}/git/refs/heads/${branch}`, '-f', `sha=${sha}`, '-F', 'force=false'])
      say(`Moved \`${branch}\` from ${move.from.slice(0, 12)} to ${short}: full runs ${verdict.passed.join(', ')} passed and none failed.`)
    } else {
      say(`\`${branch}\` stays where it is: ${move.reason}.`)
    }
  }
}
if (summary) appendFileSync(summary, `## Last known good\n\n${report.join('\n\n')}\n`)
