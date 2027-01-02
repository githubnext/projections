#!/usr/bin/env node
// Says whether the `last-known-good` branch (docs/maintainers/last-known-good.md) can move to the commit of a nightly
// full run of the Projections workflow: when that commit is known good (tools/cli/src/lib/last-known-good.ts decides),
// the branch is created there the first time and only ever fast-forwarded after that. It reads runs and refs through
// the GitHub API with `gh` and never checks a commit out: GITHUB_REPOSITORY, HEAD_SHA (the nightly run's commit), and
// GITHUB_STEP_SUMMARY for the report. By default it writes nothing and prints the command that moves the branch; the
// nightly workflow holds no credential that can. A maintainer, or their automation, runs that command, MOVE=1, which
// checks the rule again and moves the branch with their `gh`, whose token needs the `workflow` scope.
import {spawnSync} from 'node:child_process'
import {appendFileSync} from 'node:fs'
import {branchMove, commitVerdict} from '../cli/src/lib/last-known-good.ts'
import {ghCommitRuns} from '../cli/src/lib/last-known-good-github.ts'

const {GITHUB_REPOSITORY: repo, HEAD_SHA: sha, GITHUB_STEP_SUMMARY: summary, MOVE: moveFlag} = process.env
// Only MOVE=1 writes: any other value, MOVE=0 included, only reports.
const moveIt = moveFlag === '1'
const branch = 'last-known-good'
if (!repo || !sha) throw new Error('GITHUB_REPOSITORY and HEAD_SHA are required')

/** The HTTP status GitHub answers for what isn't there. */
const notFound = 404

/** Runs `gh api`, returning its parsed output, or undefined for a 404 when `missingOk`. */
function api(args, {missingOk = false} = {}) {
  // Compare responses carry every changed file's patch: callers filter them to the status with --jq.
  const result = spawnSync('gh', ['api', ...args], {encoding: 'utf8', maxBuffer: 1 << 26})
  if (result.status === 0) return result.stdout.trim() ? JSON.parse(result.stdout) : undefined
  if (missingOk && status(args) === notFound) return undefined
  throw new Error(`gh api ${args.join(' ')}: ${result.stderr.trim()}`)
}


/**
 * The HTTP status GitHub answers `gh api` with `args` (without --jq, which would filter the status line out): the
 * status line `--include` prints first (`HTTP/2.0 404 Not Found`), never gh's own words about it (decision 0234).
 */
function status(args) {
  const filtered = args.indexOf('--jq')
  const plain = filtered < 0 ? args : [...args.slice(0, filtered), ...args.slice(filtered + 2)]
  const result = spawnSync('gh', ['api', '--include', ...plain], {encoding: 'utf8', maxBuffer: 1 << 26})
  const [version, code] = (result.stdout ?? '').split('\n', 1)[0].split(' ')
  return version?.startsWith('HTTP/') ? Number(code) : undefined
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
    if (!moveIt && move.action !== 'none') {
      say(
        `\`${branch}\` can ${move.action === 'create' ? 'be created' : 'fast-forward'} at ${short}: full runs ${verdict.passed.join(', ')} passed and none failed. To move it, a maintainer or their automation runs, from a checkout of main with a gh token that has the workflow scope:`,
      )
      say(`\`\`\`sh\nMOVE=1 GITHUB_REPOSITORY=${repo} HEAD_SHA=${sha} node tools/scripts/last-known-good.mjs\n\`\`\``)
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
