// Checks what .github/ci-rules.json's schema can't: that the groups, conditions and jobs its rules refer to, and the
// browser suites it configures, exist, and that a matrix job's nextest slices are complete. The planner refuses rules
// that fail it, and the tools package's tests run it on the file.
import type {CiRules, When} from './ci-rules.schema.ts'

/**
 * Problems with one job's nextest slices, each `m/n` (https://nexte.st/docs/ci-features/partitioning/): a slice that
 * isn't `m/n`, slices of different `n`, or slices that aren't exactly 1 to n. A missing slice would skip its tests
 * without failing anything.
 */
export function sliceProblems(slices: readonly string[], where: string): string[] {
  const parsed = slices.map(slice => /^(\d+)\/(\d+)$/u.exec(slice))
  if (parsed.some(match => !match)) return [`${where}: slices must be m/n, not ${slices.join(', ')}`]
  const counts = new Set(parsed.map(match => Number(match?.[2])))
  const [count = 0] = counts
  const indexes = parsed.map(match => Number(match?.[1])).toSorted((a, b) => a - b)
  const expected = Array.from({length: count}, (_, index) => index + 1)
  if (counts.size !== 1 || indexes.join(',') !== expected.join(',')) {
    return [`${where}: slices ${slices.join(', ')} must be exactly 1/n to n/n of one n`]
  }
  return []
}

/** Whether a `contains` pattern is a regular expression, with the flags the planner gives it. */
function compiles(pattern: string): boolean {
  try {
    return new RegExp(pattern, 'mu').source.length > 0
  } catch {
    return false
  }
}

/**
 * What the schema can't check: groups, conditions, jobs and browser suites that don't exist, patterns that aren't regular
 * expressions, and incomplete nextest slices.
 */
export function ruleProblems(rules: CiRules, suites: readonly string[]): string[] {
  const problems: string[] = []
  const name = (kind: string, known: object, value: string, where: string) => {
    if (!(value in known)) problems.push(`${where}: no ${kind} ${value}`)
  }
  const visit = (when: When, where: string): void => {
    if (typeof when === 'string') return
    if ('any' in when) when.any.forEach((item, index) => visit(item, `${where}.any[${index}]`))
    else if ('not' in when) visit(when.not, `${where}.not`)
    else if ('if' in when) name('condition', rules.conditions, when.if, where)
    else if ('touches' in when) name('group', rules.groups, when.touches, where)
    else if ('reaches' in when) name('group', rules.groups, when.reaches, where)
    else if ('contains' in when) {
      for (const pattern of when.contains) if (!compiles(pattern)) problems.push(`${where}: ${pattern} isn't a regular expression`)
    }
  }
  // A selection names jobs, and a matrix job's entries, that exist.
  const selection = (selected: Record<string, true | string[]>, where: string) => {
    for (const [job, value] of Object.entries(selected)) {
      const definition = rules.jobs[job]
      if (!definition) problems.push(`${where}: no job ${job}`)
      else if (value === true && 'matrix' in definition) problems.push(`${where}: ${job} is a matrix job; name its entries`)
      else if (Array.isArray(value)) {
        const entries = 'matrix' in definition ? definition.matrix.map(entry => entry.name) : []
        for (const entry of value) if (!entries.includes(entry)) problems.push(`${where}: ${job} has no entry ${entry}`)
      }
    }
  }
  selection(rules.smoke.jobs, 'smoke.jobs')
  selection(rules.release.jobs, 'release.jobs')
  selection(rules.platforms.jobs, 'platforms.jobs')
  visit(rules.smoke.full.when, 'smoke.full')
  visit(rules.platforms.when, 'platforms')
  for (const job of [...rules.draft.jobs, ...rules.draft.only]) name('job', rules.jobs, job, 'draft')
  for (const job of rules.draft.only) if (!rules.draft.jobs.includes(job)) problems.push(`draft.only: ${job} isn't in draft.jobs`)
  for (const suite of rules.smoke.suites) if (!suites.includes(suite)) problems.push(`smoke.suites: ${suite} has no test:browser script`)
  for (const [group, {include, exclude = []}] of Object.entries(rules.groups)) {
    for (const selector of [...include, ...exclude]) {
      if (typeof selector === 'string' && selector.startsWith('@')) name('group', rules.groups, selector.slice(1), `groups.${group}`)
    }
  }
  for (const [condition, {when}] of Object.entries(rules.conditions)) visit(when, `conditions.${condition}`)
  for (const [job, definition] of Object.entries(rules.jobs)) {
    if ('when' in definition) {
      visit(definition.when, `jobs.${job}`)
      continue
    }
    definition.matrix.forEach((item, index) => visit(item.when, `jobs.${job}.matrix[${index}]`))
    // A matrix entry with a nextest `partition` is one slice of the entries with the same other values and the same
    // `when`: slices chosen under different conditions could run without each other.
    const sliced = new Map<string, string[]>()
    for (const {with: values, when} of definition.matrix) {
      const {partition, ...rest} = values
      if (partition === undefined) continue
      const key = JSON.stringify([Object.entries(rest).toSorted(([a], [b]) => a.localeCompare(b)), when])
      sliced.set(key, [...(sliced.get(key) ?? []), partition.replace(/^slice:/u, '')])
    }
    for (const [key, slices] of sliced) problems.push(...sliceProblems(slices, `jobs.${job}.matrix ${key}`))
  }
  for (const [suite, definition] of Object.entries(rules.browser.suites)) {
    if (!suites.includes(suite)) problems.push(`browser.suites: ${suite} has no test:browser script`)
    if (definition.when !== undefined) visit(definition.when, `browser.suites.${suite}`)
    if (definition.narrow) name('group', rules.groups, definition.narrow.group, `browser.suites.${suite}.narrow`)
    if (definition.chromiumShards !== undefined && typeof definition.shards !== 'number') {
      problems.push(`browser.suites.${suite}: chromiumShards needs a number of shards`)
    }
  }
  return problems
}
