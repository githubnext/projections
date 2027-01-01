#!/usr/bin/env node
// Decides what the Projections workflow (.github/workflows/ci.yml) runs for a change: CONTRIBUTING.md#what-ci-runs.
// The rules are .github/ci-rules.json; tools/cli/src/lib/ci-plan.ts applies them to the workspace and crate graph. This
// runs it on Git's list of changed files. It needs no npm install, so CI's `changes` job runs it straight after
// checkout.
//
//   node tools/scripts/ci-plan.mjs                     what a pull request from this branch runs (since origin/main)
//   node tools/scripts/ci-plan.mjs --base REF          files changed since the merge base with REF
//   node tools/scripts/ci-plan.mjs --event push        a run for that GitHub Actions event (full.events, smoke.events)
//   node tools/scripts/ci-plan.mjs --labels a,b        a pull request with those labels (full.labels, platforms.labels)
//   node tools/scripts/ci-plan.mjs --draft             a draft pull request: its cheap jobs alone (the rules' draft)
//   node tools/scripts/ci-plan.mjs --before SHA        a push: the files changed since SHA, the branch's commit before it
//                                  [--forced]          (everything when there's none to compare with, or it was forced)
//   node tools/scripts/ci-plan.mjs --plan FILE         also write the plan and its checks as JSON
//
// `npm run tools -- ci explain` says why the plan runs or skips each job.
//
// In GitHub Actions it writes each job's decision (by job ID), each condition, the affected suites and the browser
// matrices to the step's outputs, and the jobs with their reasons to its summary; elsewhere it prints the plan as JSON.
import {spawnSync} from 'node:child_process'
import {appendFileSync, writeFileSync} from 'node:fs'
import {fileURLToPath} from 'node:url'
import {parseArgs} from 'node:util'
import {changeBetween, changeSince, pushBase} from '../cli/src/lib/ci-change.ts'
import {notVersionBump} from '../cli/src/lib/ci-release.ts'
import {git} from '../cli/src/lib/repo.ts'
import {repoFacts} from '../cli/src/lib/ci-facts.ts'
import {ciPlan, executions, planOutputs} from '../cli/src/lib/ci-plan.ts'
import {loadCiRules} from '../cli/src/lib/ci-rules.ts'

const root = fileURLToPath(new URL('../../', import.meta.url))
const {values} = parseArgs({
  options: {
    base: {type: 'string', default: 'origin/main'},
    event: {type: 'string', default: 'pull_request'},
    labels: {type: 'string', default: ''},
    draft: {type: 'boolean', default: false},
    before: {type: 'string'},
    forced: {type: 'boolean', default: false},
    ref: {type: 'string', default: ''},
    plan: {type: 'string'},
  },
})
/**
 * Whether a release branch's commit's parent is on main, asked of GitHub, since CI's checkout holds two commits: main
 * is identical to it or ahead of it. Outside CI, or when GitHub can't say, it isn't.
 */
function cutOnMain(parent) {
  const repository = process.env.GITHUB_REPOSITORY
  if (!parent || !repository) return false
  const compared = spawnSync('gh', ['api', `repos/${repository}/compare/${parent}...main`, '--jq', '.status'], {encoding: 'utf8'})
  return compared.status === 0 && ['ahead', 'identical'].includes(compared.stdout.trim())
}
// Committed, staged, unstaged and untracked changes since the merge base, as `tools affected` lists them; in CI, the
// pull request's merge commit against its base. Lockfiles are compared with their versions at the merge base.
// A push compares with the branch's commit before it (`--before`), however many commits it holds, not HEAD^1.
const pushed =
  values.before === undefined
    ? undefined
    : pushBase(
        values.before,
        values.forced,
        sha => git(root, ['cat-file', '-e', `${sha}^{commit}`]) !== undefined,
        values.ref,
        () => cutOnMain(git(root, ['rev-parse', 'HEAD^1'])),
      )
const reasons = pushed && 'full' in pushed ? [pushed.full] : []
// A push to a release branch runs the release set when its commit is the version bump alone, else everything.
const notBump = pushed && 'release' in pushed ? notVersionBump(root, pushed.release) : undefined
if (notBump !== undefined) reasons.push(`a push to a release branch that isn't the version bump alone: ${notBump}`)
const release = pushed !== undefined && 'release' in pushed && notBump === undefined
let change
if (pushed && 'release' in pushed) change = changeBetween(root, pushed.release)
else if (pushed && 'since' in pushed) change = changeBetween(root, pushed.since)
else if (pushed) change = {commit: 'HEAD', paths: [], contents: undefined}
else change = changeSince(root, values.base)
const {commit, paths, contents} = change
const labels = values.labels.split(',').filter(Boolean)
const rules = loadCiRules(root)
const plan = ciPlan(repoFacts(root), rules, {paths, event: values.event, labels, contents, draft: values.draft, reasons, release})
// The plan, with the checks it runs, for the workflow's artifact: what a run decided and why, after the fact.
if (values.plan) {
  writeFileSync(
    values.plan,
    `${JSON.stringify({base: commit, event: values.event, labels, draft: values.draft, plan, checks: executions(plan, rules)}, null, 2)}\n`,
  )
}

const outputs = planOutputs(plan)

const list = items => (items.length ? items.map(item => `\`${item}\``).join(', ') : 'none')
const runs = value => (Array.isArray(value) ? list(value) : value ? 'yes' : 'no')
// When the run follows the change, each file's class and why, up to a screenful; beyond that, the count of each class.
const files = plan.full.length
  ? []
  : plan.files.length <= 40
    ? plan.files.map(file => `- \`${file.path}\`: ${file.class}. ${file.rule}`)
    : Object.entries(Object.groupBy(plan.files, file => file.class)).map(([name, items]) => `- ${items.length} ${name}`)
const modes = {
  draft: `A draft pull request: its cheap jobs alone (${list(rules.draft.jobs)}). Marking it ready for review runs its plan.`,
  smoke: `The smoke set: ${rules.smoke.description}.`,
  release: `The release set, since the cut this version commit bumps passed a full run: ${rules.release.description}.`,
  change: plan.full.length ? `Everything runs: ${plan.full.join('; ')}.` : `${plan.files.length} changed files, by .github/ci-rules.json.`,
}
const platforms = plan.platforms.length
  ? `macOS, Windows and WebKit run: ${plan.platforms.join('; ')}.`
  : "macOS, Windows and WebKit don't run (the nightly run does; the ci:platforms label runs them here), and the browser suites run in Chromium alone."
const summary = [
  '## What CI runs',
  '',
  modes[plan.mode],
  '',
  platforms,
  '',
  ...files,
  '',
  `- Touched: ${list(plan.changed)}`,
  `- Reached through them: ${list(Object.entries(plan.dependants).map(([unit, via]) => `${unit} (through ${via})`))}`,
  '',
  '| Job | Runs | Why |',
  '| --- | --- | --- |',
  ...Object.entries(plan.jobs).map(([job, value]) => `| ${job} | ${runs(value)} | ${(plan.why[job] ?? []).join('; ')} |`),
  `| browser | ${list(plan.browser.map(job => job.name))} | |`,
  `| browser-macos | ${list(plan.browserMacos.map(job => job.name))} | |`,
  '',
  `Browser suites: ${list(plan.suites)}${plan.renderers.length ? `; the renderer harness limited to ${list(plan.renderers)}` : ''}.`,
  '',
].join('\n')

if (process.env.GITHUB_OUTPUT) {
  appendFileSync(
    process.env.GITHUB_OUTPUT,
    Object.entries(outputs)
      .map(([key, value]) => `${key}=${value}\n`)
      .join(''),
  )
  if (process.env.GITHUB_STEP_SUMMARY) appendFileSync(process.env.GITHUB_STEP_SUMMARY, summary)
  console.log(summary)
} else {
  console.log(JSON.stringify(plan, null, 2))
}
