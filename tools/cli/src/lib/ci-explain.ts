// Why a CI plan (ci-plan.ts) runs or skips each job and suite: each file's class and rule, the dependency chain that
// reached each workspace and crate, and each `when` traced to the predicates that held or didn't. `tools ci explain`
// prints it; it reads the same plan and execution list CI's `changes` job does.
import type {RepoFacts} from './ci-facts.ts'
import {selects} from './ci-modes.ts'
import {executions, type CiPlan, type Execution} from './ci-plan.ts'
import {changes, holds, resolveGroups, type CiRules, type Context, type When} from './ci-rules.ts'
import {matches} from './repo.ts'
import {changedPathsShown, fewItems} from '../constants.ts'

export interface Trace {
  holds: boolean
  text: string
  children: Trace[]
}

export interface Explanation {
  mode: CiPlan['mode']
  /** Why macOS, Windows and WebKit run; empty when they don't. */
  platforms: string[]
  full: string[]
  files: {path: string; class: string; rule: string}[]
  touched: string[]
  /** Each reached workspace or crate that isn't touched, with the chain of dependencies back to a touched one. */
  reached: {unit: string; through: string[]}[]
  /** Each job and matrix entry, run or skipped, with the trace of its `when`. */
  jobs: {check: string; runs: boolean; why: string[]}[]
  /** Each browser suite, run or skipped, and why. */
  suites: {suite: string; runs: boolean; why: string[]}[]
  checks: Execution[]
}

const few = (items: readonly string[], limit = fewItems) =>
  items.length > limit ? `${items.slice(0, limit).join(', ')} and ${items.length - limit} more` : items.join(', ')

/** Whether a matrix job's entry runs: the plan lists the entries it runs, and a job it doesn't plan runs none. */
const matrixRuns = (planned: boolean | string[] | undefined, entry: string) => Array.isArray(planned) && planned.includes(entry)

/** The chain from a reached unit back to the touched one it depends on: [unit, via, …, touched]. */
function chain(plan: CiPlan, unit: string): string[] {
  const path = [unit]
  for (let via = plan.dependants[unit]; via !== undefined; via = plan.dependants[via]) path.push(via)
  return path
}

/** What a change to the files a fact names is, by the fact. */
const changedFacts: Record<'coverage' | 'mutants', string> = {
  coverage: 'changes a file a coverage gate watches',
  mutants: 'changes a file a cargo-mutants configuration examines',
}

export function planContext(
  plan: CiPlan,
  rules: CiRules,
  facts: RepoFacts,
  {read, guarded}: Partial<Pick<Context, 'read' | 'guarded'>> = {},
): Context {
  return {
    rules,
    groups: resolveGroups(rules, facts),
    docsOnly: plan.docsOnly,
    paths: plan.files.map(file => file.path),
    mutants: facts.mutants,
    coverageWatch: facts.coverageWatch,
    touched: new Set(plan.changed),
    reached: new Map([...plan.changed.map(unit => [unit, unit] as const), ...Object.entries(plan.dependants)]),
    codePaths: plan.files.filter(file => file.class === 'code').map(file => file.path),
    read: read ?? (() => undefined),
    guarded: guarded ?? (() => false),
    osModules: facts.osModules,
  }
}

export function trace(when: When, context: Context, plan: CiPlan): Trace {
  const leaf = (text: string): Trace => ({holds: holds(when, context), text, children: []})
  if (when === 'always') return leaf('always')
  if (when === 'never') return leaf('never: full runs only')
  if (when === 'docsOnly') return leaf('every changed file is documentation')
  if (when === 'osGuarded') {
    const hits = context.codePaths.filter(path => matches(path, context.osModules) || context.guarded(path))
    return leaf(hits.length ? `edits code guarded for one OS: ${few(hits)}` : 'edits code guarded for one OS')
  }
  if ('any' in when) return {holds: holds(when, context), text: 'any of', children: when.any.map(item => trace(item, context, plan))}
  if ('not' in when) return {holds: holds(when, context), text: 'not', children: [trace(when.not, context, plan)]}
  if ('if' in when) {
    const condition = context.rules.conditions[when.if]
    return {
      holds: holds(when, context),
      text: `${when.if}: ${condition?.description}`,
      children: condition ? [trace(condition.when, context, plan)] : [],
    }
  }
  if ('changes' in when) {
    const what = Array.isArray(when.changes) ? `changes ${few(when.changes, changedPathsShown)}` : changedFacts[when.changes.facts]
    const hits = context.paths.filter(path => changes(when.changes, context, path))
    return leaf(hits.length ? `${what}: ${few(hits)}` : what)
  }
  if ('contains' in when) {
    const hits = context.codePaths.filter(path => holds({contains: when.contains}, {...context, codePaths: [path]}))
    return leaf(hits.length ? `contains platform-conditional code: ${few(hits)}` : `a changed file contains ${few(when.contains, 2)}`)
  }
  const name = 'touches' in when ? when.touches : when.reaches
  const members = [...(context.groups.get(name) ?? [])]
  if ('touches' in when) {
    const hits = members.filter(unit => context.touched.has(unit))
    return leaf(hits.length ? `touches ${name}: ${few(hits)}` : `touches ${name}`)
  }
  const hits = members.filter(unit => context.reached.has(unit))
  const shown = hits.map(unit => (context.touched.has(unit) ? unit : `${unit} (through ${chain(plan, unit).slice(1).join(' ← ')})`))
  return leaf(hits.length ? `reaches ${name}: ${few(shown, 2)}` : `reaches ${name}`)
}

/** A trace as indented lines, each marked ✓ (holds) or ✗. */
export function traceLines(item: Trace, depth = 0): string[] {
  return [`${'  '.repeat(depth)}${item.holds ? '✓' : '✗'} ${item.text}`, ...item.children.flatMap(child => traceLines(child, depth + 1))]
}

/** Why the plan's mode or the platforms decide a job or entry whatever its `when`; undefined when its `when` does. */
function decided(plan: CiPlan, rules: CiRules, job: string, entry?: string): string[] | undefined {
  const selected = (selection: Record<string, true | string[]>) => selects(selection, job, entry)
  if (plan.mode === 'draft' && !rules.draft.jobs.includes(job)) return [`✗ a draft runs only ${rules.draft.jobs.join(', ')}`]
  if (plan.mode === 'release') {
    return selected(rules.release.jobs) ? [`✓ ${rules.release.description}`] : [`✗ the release set leaves it out`]
  }
  if (plan.mode !== 'draft' && rules.draft.only.includes(job)) return ['✗ drafts alone run it']
  if (plan.mode === 'smoke') {
    return selected(rules.smoke.jobs) ? [`✓ ${rules.smoke.description}`] : [`✗ the smoke set leaves it out`]
  }
  if (!plan.platforms.length && selected(rules.platforms.jobs)) {
    return [`✗ macOS, Windows and WebKit don't run: ${rules.platforms.description}`]
  }
  return undefined
}

export function explain(plan: CiPlan, rules: CiRules, facts: RepoFacts, access?: Partial<Pick<Context, 'read' | 'guarded'>>): Explanation {
  const context = planContext(plan, rules, facts, access)
  const full = plan.full.length ? [`Everything runs: ${plan.full.join('; ')}`] : undefined
  // A job limited to other events never runs for this one, full run or not, whatever its `when`.
  const traced = (job: string, when: When, entry?: string) => {
    const events = rules.jobs[job]?.events
    if (events && !events.includes(plan.event)) return [`✗ runs for ${events.join(', ')} only, not ${plan.event}`]
    return decided(plan, rules, job, entry) ?? full ?? traceLines(trace(when, context, plan))
  }
  const jobs = Object.entries(rules.jobs).flatMap(([job, definition]) =>
    'when' in definition
      ? [{check: job, runs: plan.jobs[job] === true, why: traced(job, definition.when)}]
      : definition.matrix.map(entry => ({
          check: `${job} (${entry.name})`,
          runs: matrixRuns(plan.jobs[job], entry.name),
          why: traced(job, entry.when, entry.name),
        })),
  )
  const suites = facts.browserSuites.map(({path, uses}) => {
    const runs = plan.suites.includes(path)
    if (full) return {suite: path, runs, why: full}
    const why: string[] = []
    const reachedBy = [path, ...uses].filter(unit => context.reached.has(unit))
    for (const unit of reachedBy) {
      why.push(
        `✓ the change reaches ${unit === path ? 'it' : `${unit}, which it builds or tests`}${context.touched.has(unit) ? '' : ` (through ${chain(plan, unit).slice(1).join(' ← ')})`}`,
      )
    }
    if (!reachedBy.length) why.push('✗ the change reaches neither it nor a workspace it builds or tests')
    const when = rules.browser.suites[path]?.when
    if (when !== undefined) why.push(...traceLines(trace(when, context, plan)))
    if (runs && rules.browser.suites[path]?.narrow && plan.renderers.length) {
      why.push(`narrowed to ${plan.renderers.join(', ')}: the other renderers' tests are left out with --grep-invert`)
    }
    return {suite: path, runs, why}
  })
  return {
    mode: plan.mode,
    platforms: plan.platforms,
    full: plan.full,
    files: plan.files.map(({path, class: fileClass, rule}) => ({path, class: fileClass, rule})),
    touched: plan.changed,
    reached: Object.keys(plan.dependants).map(unit => ({unit, through: chain(plan, unit).slice(1)})),
    jobs,
    suites,
    checks: executions(plan, rules),
  }
}
