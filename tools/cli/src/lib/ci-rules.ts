// Reads .github/ci-rules.json and evaluates its `when` predicates against a change. The file's shape is
// ci-rules.schema.ts's; this module imports only its types, so CI's `changes` job runs it without an install, and the
// tools package's tests validate the file against the schema.
import type {CiRules, When} from './ci-rules.schema.ts'
import type {RepoFacts} from './ci-facts.ts'
import type {Unit} from './packages.ts'
import {matches, readText} from './repo.ts'
import {isRecord, parseJsonValue} from './guards.ts'

export type {CiRules, When}

export const RULES = '.github/ci-rules.json'

export function loadCiRules(root: string): CiRules {
  const text = readText(root, RULES)
  const rules = text === undefined ? undefined : parseJsonValue(text, RULES)
  if (!isCiRules(rules)) {
    throw new Error(`${RULES} is missing or has no files, jobs or browser`)
  }
  return rules
}

/** The workspaces and crates in each group. */
export function resolveGroups(rules: CiRules, facts: RepoFacts): Map<string, Set<string>> {
  const units = facts.units.map(unit => unit.path)
  const resolved = new Map<string, Set<string>>()
  const resolve = (name: string, stack: string[]): Set<string> => {
    const done = resolved.get(name)
    if (done) return done
    const definition = rules.groups[name]
    if (!definition) throw new Error(`${RULES}: no group ${name}`)
    if (stack.includes(name)) throw new Error(`${RULES}: group ${[...stack, name].join(' → ')} refers to itself`)
    type Selector = (typeof definition.include)[number]
    const select = (selector: Selector): string[] => {
      if (typeof selector === 'string') {
        return selector.startsWith('@')
          ? [...resolve(selector.slice(1), [...stack, name])]
          : units.filter(path => matches(path, [selector]))
      }
      if ('kind' in selector) return facts.units.filter(unit => unit.kinds.includes(selector.kind)).map(unit => unit.path)
      if (selector.facts === 'coverage') return facts.coverage
      return facts.harnessRenderers.map(renderer => `packages/renderers/${renderer}`)
    }
    const excluded = new Set((definition.exclude ?? []).flatMap(select))
    const members = new Set(definition.include.flatMap(select).filter(path => !excluded.has(path)))
    resolved.set(name, members)
    return members
  }
  for (const name of Object.keys(rules.groups)) resolve(name, [])
  return resolved
}

/**
 * The workspaces and crates a change reaches, each with its witness: the unit it depends on that led there (itself,
 * for those the change touches). Dependants are followed only from units that contain or build in a changed file, not
 * from crates whose tests alone read one.
 */
export function reach(
  units: readonly Pick<Unit, 'path' | 'dependsOn'>[],
  touched: Iterable<string>,
  tested: ReadonlySet<string>,
): Map<string, string> {
  const reverse = new Map<string, string[]>()
  for (const unit of units) {
    for (const dependency of unit.dependsOn) reverse.set(dependency, [...(reverse.get(dependency) ?? []), unit.path])
  }
  const witness = new Map<string, string>()
  for (const unit of touched) witness.set(unit, unit)
  const queue = [...witness.keys()].filter(unit => !tested.has(unit)).toSorted()
  const expanded = new Set(queue)
  for (let unit = queue.shift(); unit !== undefined; unit = queue.shift()) {
    for (const dependant of (reverse.get(unit) ?? []).toSorted()) {
      if (!witness.has(dependant)) witness.set(dependant, unit)
      if (expanded.has(dependant)) continue
      expanded.add(dependant)
      queue.push(dependant)
    }
  }
  return witness
}

/** What a predicate is evaluated against: a pull request that follows its change. */
export interface Context {
  rules: CiRules
  groups: Map<string, Set<string>>
  docsOnly: boolean
  paths: readonly string[]
  mutants: RepoFacts['mutants']
  coverageWatch: RepoFacts['coverageWatch']
  /** Workspaces and crates containing, building in or reading a changed file. */
  touched: ReadonlySet<string>
  /** Those, and everything depending on one that contains or builds in a changed file: each with its witness. */
  reached: ReadonlyMap<string, string>
  /** The changed files whose class is code (a lockfile's included), which `contains` reads. */
  codePaths: readonly string[]
  /**
   * The changed lines of a file, three lines of context around each, before and after (ci-guards.ts's changedText);
   * a new or deleted file whole; undefined when neither version is known.
   */
  read: (path: string) => string | undefined
  /** Whether a change to a file edits a line an OS guard covers (ci-guards.ts's editsGuarded). */
  guarded: (path: string) => boolean
  /** Globs of the module files an OS guard covers from the file that declares them. */
  osModules: readonly string[]
}

function group(context: Context, name: string): Set<string> {
  const members = context.groups.get(name)
  if (!members) throw new Error(`${RULES}: no group ${name}`)
  return members
}

/** Whether a changed path is one a `changes` predicate names. */
export function changes(what: Extract<When, {changes: unknown}>['changes'], context: Context, path: string): boolean {
  if (Array.isArray(what)) return matches(path, what)
  if (what.facts === 'coverage') return matches(path, context.coverageWatch)
  return matches(path, context.mutants.examine) && !matches(path, context.mutants.exclude)
}

export function holds(when: When, context: Context): boolean {
  if (when === 'always') return true
  if (when === 'never') return false
  if (when === 'docsOnly') return context.docsOnly
  if (when === 'osGuarded') return context.codePaths.some(path => matches(path, context.osModules) || context.guarded(path))
  if ('any' in when) return when.any.some(item => holds(item, context))
  if ('not' in when) return !holds(when.not, context)
  if ('if' in when) {
    const condition = context.rules.conditions[when.if]
    if (!condition) throw new Error(`${RULES}: no condition ${when.if}`)
    return holds(condition.when, context)
  }
  if ('changes' in when) {
    return context.paths.some(path => changes(when.changes, context, path))
  }
  if ('contains' in when) {
    const patterns = when.contains.map(pattern => new RegExp(pattern, 'mu'))
    return context.codePaths.some(path => {
      const text = context.read(path)
      return text !== undefined && patterns.some(pattern => pattern.test(text))
    })
  }
  if ('touches' in when) return [...group(context, when.touches)].some(unit => context.touched.has(unit))
  return [...group(context, when.reaches)].some(unit => context.reached.has(unit))
}

/** The reason a job gives when everything runs; the plan's `full` says why it does. */
export const FULL = 'Everything runs'

/** Why a predicate holds: the descriptions of the named conditions on the way. */
export function reasons(when: When, context: Context): string[] {
  if (typeof when === 'string' || !holds(when, context)) return []
  if ('any' in when) return [...new Set(when.any.flatMap(item => reasons(item, context)))]
  if ('if' in when) {
    const condition = context.rules.conditions[when.if]
    return condition ? [condition.description] : []
  }
  return []
}

/** Whether parsed rules have the files, jobs and browser suites everything else relies on: the file is only JSON. */
/**
 * Whether a parsed .github/ci-rules.json has what the planner starts from: files, jobs and browser suites.
 * Without TypeBox at run time (see above) it checks those fields, not their contents; the tools package's tests
 * validate the whole file against ci-rules.schema.ts.
 */
function isCiRules(value: unknown): value is CiRules {
  return (
    isRecord(value) &&
    Array.isArray(value.files) &&
    value.files.length > 0 &&
    isRecord(value.jobs) &&
    isRecord(value.browser) &&
    isRecord(value.browser.suites)
  )
}
