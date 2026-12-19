// Replays CI plans under two versions of the rules and planner: those at a base ref (usually origin/main) and the
// working tree's. For a change to .github/ci-rules.json or the planner, it shows what would run differently for the
// last merged pull requests and for every tracked file alone, at the level of checks (suites, projects, shards and
// filters included) and in runner-minutes. `tools ci replay` runs it locally; it isn't a CI step.
import {spawnSync} from 'node:child_process'
import {mkdtempSync, rmSync} from 'node:fs'
import {tmpdir} from 'node:os'
import {join} from 'node:path'
import {pathToFileURL} from 'node:url'
import type {Change, CiPlan, Execution} from './ci-plan.ts'
import type {CiRules} from './ci-rules.ts'
import {git} from './repo.ts'
import {harnessShard, macosBuild, macosShard, workflowMacosBuild, type MacosBuild} from './ci-harness-price.ts'
import {ciPrices, kindExamples, kindsListed, oneDecimalPlace, plannerArchiveBytes, shortCommitLength} from '../constants.ts'
import {isRecord, isString, parseJson, shape, type Guard} from './guards.ts'

/** Runner-minutes per check, from `constants.ts`. */
export const PRICES = ciPrices

export interface Priced {
  runners: number
  minutes: number
  macos: number
  checks: string[]
  unpriced: string[]
}

/** JSON with object keys sorted, so two executions that differ only in key order compare equal. */
function canonical(value: unknown): string {
  return JSON.stringify(value, (_, item: unknown) =>
    typeof item === 'object' && item !== null && !Array.isArray(item)
      ? Object.fromEntries(Object.entries(item).toSorted(([a], [b]) => a.localeCompare(b)))
      : item,
  )
}

export function price(checks: readonly Execution[], build: MacosBuild = 'shared'): Priced {
  const priced: Priced = {runners: 0, minutes: 0, macos: 0, checks: checks.map(canonical).toSorted(), unpriced: []}
  for (const check of checks) {
    let minutes: number | undefined
    if (check.shard !== undefined && check.job in PRICES.shards) minutes = PRICES.shards[check.job]
    else if (check.job === 'browser-macos') minutes = macosShard(check, build)
    else if (check.check === 'browser (rest)') {
      const suites = check.suites ?? []
      for (const suite of suites) if (!(suite in PRICES.rest.suites)) priced.unpriced.push(`browser (rest): ${suite}`)
      minutes = PRICES.rest.setup + suites.reduce((sum, suite) => sum + (PRICES.rest.suites[suite] ?? 0), 0)
    } else if (check.job === 'browser') {
      minutes = check.project
        ? (harnessShard(check) ?? (check.grepInvert ? PRICES.narrowed : PRICES.browser)[check.project])
        : PRICES.browser[check.suites?.[0] ?? '']
    } else minutes = PRICES.checks[check.check]
    if (minutes === undefined) priced.unpriced.push(check.check)
    priced.runners += 1
    priced.minutes += minutes ?? 0
    if (check.job === 'browser-macos' || check.with?.os?.startsWith('macos')) priced.macos += minutes ?? 0
  }
  const shared = macosBuild(checks, build)
  priced.runners += shared.checks.length
  priced.minutes += shared.minutes
  priced.macos += shared.minutes
  priced.checks = [...priced.checks, ...shared.checks.map(canonical)].toSorted()
  return priced
}

/** A planner: the rules and plan functions of one version of tools/cli/src/lib. */
export interface Planner {
  rules: CiRules
  plan: (change: Change) => CiPlan
  checks: (plan: CiPlan) => Execution[]
  /** How its workflow builds for the macOS shards, which prices them. */
  macosBuild: MacosBuild
}

interface PlannerModules {
  facts: {repoFacts: (root: string) => unknown}
  plan: {ciPlan: (facts: unknown, rules: CiRules, change: Change) => CiPlan; executions?: (plan: CiPlan, rules: CiRules) => Execution[]}
  rules: {loadCiRules: (root: string) => CiRules}
}

// A planner module from another ref exports these functions, with the signatures this planner calls: a module can be
// checked for them by name only. A plan module from before `executions` has none, and `fallback` stands in for it.
const exportsFunction = (module: unknown, name: string) => isRecord(module) && typeof module[name] === 'function'
const isFactsModule = (module: unknown): module is PlannerModules['facts'] => exportsFunction(module, 'repoFacts')
const isPlanModule = (module: unknown): module is PlannerModules['plan'] =>
  isRecord(module) && exportsFunction(module, 'ciPlan') && (module.executions === undefined || exportsFunction(module, 'executions'))
const isRulesModule = (module: unknown): module is PlannerModules['rules'] => exportsFunction(module, 'loadCiRules')

/** The planner in `lib` (a tools/cli/src/lib directory), with the rules under `rulesRoot`, on this checkout's graph. */
export async function loadPlanner(
  root: string,
  lib: string,
  rulesRoot: string,
  fallback?: (plan: CiPlan, rules: CiRules) => Execution[],
): Promise<Planner> {
  const load = async <T>(name: string, guard: Guard<T>) => {
    const module: unknown = await import(pathToFileURL(join(lib, name)).href)
    if (!guard(module)) throw new Error(`${join(lib, name)} isn't the planner module expected: a planner from another time?`)
    return module
  }
  const facts = await load('ci-facts.ts', isFactsModule)
  const plan = await load('ci-plan.ts', isPlanModule)
  const rules = (await load('ci-rules.ts', isRulesModule)).loadCiRules(rulesRoot)
  const repo = facts.repoFacts(root)
  const executions = plan.executions
  const checks = executions ?? fallback
  if (!checks) throw new Error(`${lib} has no execution plan`)
  return {
    rules,
    plan: change => plan.ciPlan(repo, rules, change),
    checks: item => checks(item, rules),
    macosBuild: workflowMacosBuild(rulesRoot),
  }
}

/** A copy of the planner and rules at `ref`, in a temporary directory, and how to remove it. */
export function checkoutPlanner(root: string, ref: string): {directory: string; remove: () => void} {
  const directory = mkdtempSync(join(tmpdir(), 'ci-replay-'))
  // All of tools/cli/src, not only lib/: the planner's modules import beyond it (`../constants.ts`). The workflow says
  // how it builds for the macOS shards (`Planner.macosBuild`).
  const archive = spawnSync('git', ['archive', ref, 'tools/cli/src', '.github/ci-rules.json', '.github/workflows/ci.yml'], {
    cwd: root,
    maxBuffer: plannerArchiveBytes,
  })
  if (archive.status !== 0) throw new Error(`git archive ${ref} failed: ${archive.stderr.toString()}`)
  const tar = spawnSync('tar', ['-x', '-C', directory], {input: archive.stdout})
  if (tar.status !== 0) throw new Error(`tar failed: ${tar.stderr.toString()}`)
  return {directory, remove: () => rmSync(directory, {recursive: true, force: true})}
}

export interface Commit {
  sha: string
  subject: string
  paths: string[]
}

/** The last `count` commits on `ref`'s first-parent history (squash-merged pull requests), with their changed files. */
export function mergedCommits(root: string, ref: string, count: number): Commit[] {
  const log = git(root, ['log', '--first-parent', `-n${count}`, '--format=%H%x09%s', ref]) ?? ''
  return log
    .split('\n')
    .filter(Boolean)
    .map(line => {
      const [sha = '', subject = ''] = line.split('\t')
      const diff = git(root, ['diff-tree', '--no-commit-id', '--name-only', '-r', '--no-renames', `${sha}^`, sha])
      // A shallow clone's last commit has no parent to compare with: replaying it as an empty change would be wrong.
      if (diff === undefined) {
        throw new Error(`Can't diff ${sha.slice(0, shortCommitLength)} with its parent; fetch more history (git fetch --deepen ${count})`)
      }
      return {sha, subject, paths: diff.split('\n').filter(Boolean)}
    })
}

export interface Difference {
  name: string
  added: string[]
  removed: string[]
  changedChecks: string[]
  minutes: number
}

export interface Side {
  runners: number
  minutes: number
  macos: number
}

/** Files whose plans differ in the same way. */
export interface Kind {
  count: number
  added: string[]
  removed: string[]
  changed: string[]
  examples: string[]
}

export interface Replay {
  commits: {before: Side; after: Side; selective: {before: Side; after: Side}; full: number; differences: Difference[]}
  files?: {count: number; changed: number; minutes: number; kinds: Kind[]}
  unpriced: string[]
}

/** A difference with its minutes rounded for the report, after any sums. */
const round = (item: Difference): Difference => ({...item, minutes: Math.round(item.minutes * oneDecimalPlace) / oneDecimalPlace})

const side = (items: readonly Priced[]): Side => ({
  runners: items.reduce((sum, item) => sum + item.runners, 0),
  minutes: Math.round(items.reduce((sum, item) => sum + item.minutes, 0)),
  macos: Math.round(items.reduce((sum, item) => sum + item.macos, 0)),
})

/** A priced check's name, from the execution `price` serialized. */
const checkName = (check: string) => parseJson(check, shape({check: isString}), 'A priced check').check

/** What differs between two priced plans: checks added and removed, and checks kept whose suites, shards or filters changed. */
function difference(name: string, before: Priced, after: Priced): Difference | undefined {
  const [a, b] = [before.checks.map(checkName), after.checks.map(checkName)]
  if (before.checks.join('\n') === after.checks.join('\n')) return undefined
  // Each name's first execution before, as `a.indexOf` finds it.
  const was = new Map<string, string>()
  for (const check of before.checks) if (!was.has(checkName(check))) was.set(checkName(check), check)
  const changedChecks = b.filter(check => {
    const execution = was.get(check)
    return execution !== undefined && !after.checks.includes(execution)
  })
  return {
    name,
    added: b.filter(check => !a.includes(check)),
    removed: a.filter(check => !b.includes(check)),
    changedChecks,
    minutes: after.minutes - before.minutes,
  }
}

export function replay(
  before: Planner,
  after: Planner,
  commits: readonly Commit[],
  files: readonly string[] | undefined,
  root: string,
): Replay {
  const unpriced = new Set<string>()
  const run = (planner: Planner, change: Change) => {
    const priced = price(planner.checks(planner.plan(change)), planner.macosBuild)
    for (const check of priced.unpriced) unpriced.add(check)
    return priced
  }
  const rows = commits.map(commit => {
    const contents = {
      before: (path: string) => git(root, ['show', `${commit.sha}^:${path}`]),
      after: (path: string) => git(root, ['show', `${commit.sha}:${path}`]),
    }
    const change = {paths: commit.paths, contents}
    const plan = before.plan(change)
    return {commit, full: plan.full.length > 0, before: run(before, change), after: run(after, change)}
  })
  const selective = rows.filter(row => !row.full)
  const result: Replay = {
    commits: {
      before: side(rows.map(row => row.before)),
      after: side(rows.map(row => row.after)),
      selective: {before: side(selective.map(row => row.before)), after: side(selective.map(row => row.after))},
      full: rows.length - selective.length,
      differences: rows.flatMap(row => difference(row.commit.subject, row.before, row.after) ?? []).map(round),
    },
    unpriced: [],
  }
  if (files) {
    const kinds = new Map<string, Kind>()
    let minutes = 0
    let changed = 0
    for (const path of files) {
      const found = difference(path, run(before, {paths: [path]}), run(after, {paths: [path]}))
      if (!found) continue
      changed++
      minutes += found.minutes
      const key = JSON.stringify([found.added, found.removed, found.changedChecks])
      const kind = kinds.get(key) ?? {count: 0, added: found.added, removed: found.removed, changed: found.changedChecks, examples: []}
      kind.count++
      if (kind.examples.length < kindExamples) kind.examples.push(path)
      kinds.set(key, kind)
    }
    result.files = {
      count: files.length,
      changed,
      minutes: Math.round(minutes),
      kinds: [...kinds.values()].toSorted((a, b) => b.count - a.count).slice(0, kindsListed),
    }
  }
  result.unpriced = [...unpriced].toSorted()
  return result
}
