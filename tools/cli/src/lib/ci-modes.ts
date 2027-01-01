// How a CI plan (ci-plan.ts) is made, by three sections of .github/ci-rules.json (CONTRIBUTING.md#what-ci-runs,
// decision 0226):
//
// - `draft`: a draft pull request without a `full` label runs only the draft's cheap jobs.
// - `smoke`: its events (a push to main) run only the smoke set, unless the pushed change holds its `full`, or is
//   documentation alone, which runs what a pull request's would.
// - `release`: a release's version commit, a push to a release branch that is the version bump alone, runs only the
//   release set.
// - `platforms`: macOS, Windows and WebKit run in a full run, with its label, or for a change its `when` holds for;
//   otherwise their jobs are left out and every browser suite runs in Chromium alone.
import type {Layout} from './ci-browser.ts'
import type {ClassifiedFile} from './ci-files.ts'
import {FULL, holds, reasons, type CiRules, type Context, type When} from './ci-rules.ts'

/** How a plan is made: a draft's cheap jobs, the smoke set, the release set, or following the change (or everything). */
export type Mode = 'draft' | 'smoke' | 'release' | 'change'

export interface Run {
  mode: Mode
  /** Why everything runs; empty when it doesn't. */
  full: string[]
  docsOnly: boolean
  /** Why macOS, Windows and WebKit run; empty when they don't. */
  platforms: string[]
}

/** The event, labels and draft state a plan is made for. */
export interface Trigger {
  event: string
  labels: readonly string[]
  draft: boolean
  /** Why everything runs, from outside the change. */
  reasons: readonly string[]
  /** Whether the run is a release's version commit, which runs the release set (ci-release.ts decides). */
  release?: boolean
}

/** Why each full file runs everything: its rule, with the files it matched. */
function fullFiles(files: readonly ClassifiedFile[]): string[] {
  const groups = Object.groupBy(
    files.filter(file => file.class === 'full'),
    file => file.rule,
  )
  return Object.entries(groups).map(([rule, matched]) => `${rule} (${(matched ?? []).map(file => file.path).join(', ')})`)
}

/** Why the platforms run in a plan that follows its change: a label, or the reasons `platforms.when` gives. */
function platformReasons(rules: CiRules, labels: readonly string[], state: Context): string[] {
  const labelled = labels.filter(label => rules.platforms.labels.includes(label)).map(label => `the ${label} label`)
  if (labelled.length) return labelled
  if (!holds(rules.platforms.when, state)) return []
  const given = reasons(rules.platforms.when, state)
  if (given.length) return given
  return [rules.platforms.description]
}

/** The plan's mode and why everything and the platforms run. `base` is the change on its own, not a full run. */
export function runOf(
  rules: CiRules,
  files: readonly ClassifiedFile[],
  base: Context,
  {event, labels, draft, reasons: given, release = false}: Trigger,
): Run {
  if (release) return {mode: 'release', full: [], docsOnly: false, platforms: []}
  const fullLabels = labels.filter(label => rules.full.labels.includes(label))
  if (draft && event === 'pull_request' && !fullLabels.length) return {mode: 'draft', full: [], docsOnly: base.docsOnly, platforms: []}
  const smoke = rules.smoke.events.includes(event)
  const smokeFull = smoke && holds(rules.smoke.full.when, base) ? [rules.smoke.full.description] : []
  const full = [
    ...given,
    ...(rules.full.events.includes(event) ? [`a ${event} run`] : []),
    ...fullLabels.map(label => `the ${label} label`),
    ...(smoke ? smokeFull : fullFiles(files)),
  ]
  if (full.length) return {mode: 'change', full, docsOnly: false, platforms: [FULL]}
  if (smoke && !base.docsOnly) return {mode: 'smoke', full, docsOnly: false, platforms: []}
  return {mode: 'change', full, docsOnly: base.docsOnly, platforms: platformReasons(rules, labels, base)}
}

/** Whether a selection (`smoke.jobs`, `platforms.jobs`) names a job, or a matrix job's entry. */
export function selects(selection: Record<string, true | string[]>, job: string, entry?: string): boolean {
  const selected = selection[job]
  return selected === true || (entry !== undefined && Array.isArray(selected) && selected.includes(entry))
}

/** Whether a job or matrix entry runs, by the run's mode, the platforms and its `when`. */
export function decides(rules: CiRules, run: Run, state: Context): (when: When, job: string, entry?: string) => boolean {
  const draftOnly = new Set(rules.draft.only)
  return (when, job, entry) => {
    if (run.mode === 'draft') return rules.draft.jobs.includes(job) && holds(when, state)
    if (run.mode === 'release') return selects(rules.release.jobs, job, entry)
    if (draftOnly.has(job)) return false
    if (run.mode === 'smoke') return selects(rules.smoke.jobs, job, entry)
    if (!run.platforms.length && selects(rules.platforms.jobs, job, entry)) return false
    return run.full.length > 0 || holds(when, state)
  }
}

/**
 * The browser suites' shards: on Linux, every project's, or without the platforms the Chromium ones (a suite's
 * `chromiumShards`, and the harness without its WebKit projects); on macOS, only with the platforms.
 */
export function layouts(rules: CiRules, platforms: boolean): {linux: Layout; macos: Layout} {
  const linux: Layout = {}
  const macos: Layout = {}
  const webkit = new Set(rules.platforms.projects)
  for (const [suite, {shards, chromiumShards, macos: projects}] of Object.entries(rules.browser.suites)) {
    if (typeof shards === 'number') linux[suite] = {'': platforms ? shards : (chromiumShards ?? shards)}
    else if (shards !== undefined) {
      linux[suite] = platforms ? shards : Object.fromEntries(Object.entries(shards).filter(([project]) => !webkit.has(project)))
    }
    if (projects && platforms) macos[suite] = projects
  }
  return {linux, macos}
}
