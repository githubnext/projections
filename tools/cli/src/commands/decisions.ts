// `decisions`: the settled decisions, invariants and principles relevant to a topic or a change (.decisions/).
import {TOOLS} from '../lib/gates.ts'
import type {DecisionSource} from '../lib/decision-format.ts'
import {decisionSources, loadDecisions, shownPath, trackedFiles} from '../lib/decision-records.ts'
import {governing, merge, searchDecisions, standing, visible, type Reason} from '../lib/decisions.ts'
import {changedFiles, resolveBase} from '../lib/git.ts'
import {clip} from '../lib/markdown.ts'
import {matches} from '../lib/repo.ts'
import {UsageError} from './work/change-set.ts'
import {decisionSummaryLength, gateProblemLimit} from '../constants.ts'

export interface DecisionsOptions {
  changed: boolean
  paths: string[]
  all: boolean
  includeSuperseded: boolean
  since?: string | undefined
  limit: number
}

/** Files changed in each source's repository since its merge base (or `since`), committed or not. */
function changedIn(since: string | undefined) {
  const cache = new Map<string, string[]>()
  return (source: DecisionSource) => {
    const known = cache.get(source.root)
    if (known) return known
    const base = resolveBase(source.root, since)
    if (since && !base) throw new UsageError(`Unknown ref ${since}`, 'Pass a branch, tag or commit: --since origin/main')
    const files = changedFiles(source.root, base).map(change => change.path)
    cache.set(source.root, files)
    return files
  }
}

/** The given paths (new files too) and the tracked files the given globs match, in each source's repository. */
function pathsIn(globs: readonly string[]) {
  const cache = new Map<string, string[]>()
  const literal = globs.filter(glob => !/[*?]/u.test(glob))
  return (source: DecisionSource) => {
    const known = cache.get(source.root)
    if (known) return known
    const files = [...new Set([...literal, ...trackedFiles(source.root).filter(path => matches(path, globs))])]
    cache.set(source.root, files)
    return files
  }
}

export function decisionsReport(root: string, words: readonly string[], options: DecisionsOptions, env: NodeJS.ProcessEnv = process.env) {
  if (!words.length && !options.changed && !options.paths.length && !options.all) {
    throw new UsageError(
      'Name a topic, or choose decisions by --changed, --paths or --all',
      `${TOOLS} decisions --changed, or ${TOOLS} decisions <words…>`,
    )
  }
  // Paths are shown from where the command ran when an embedding repository adds records, so both sets read alike.
  const extra = decisionSources(root, env).length > 1
  const from = extra ? (env.INIT_CWD ?? process.cwd()) : root
  const loaded = loadDecisions(root, {env, from})
  const shown = loaded.decisions.filter(decision => visible(decision, options.includeSuperseded))
  const selections: Reason[][] = []
  if (words.length) selections.push(searchDecisions(shown, words).slice(0, options.limit))
  if (options.changed) selections.push(governing(shown, changedIn(options.since)))
  if (options.paths.length) selections.push(governing(shown, pathsIn(options.paths)))
  if (options.changed || options.paths.length) selections.push(standing(shown))
  if (options.all) selections.push(shown.map(decision => ({decision, why: [], score: 0})))
  const chosen = merge(...selections)
  const next = [
    ...(chosen.length ? ['Read the records that apply, and follow them. A change to one is a new record that supersedes it.'] : []),
    ...(words.length && !chosen.length ? [`${TOOLS} decisions <other words>`, `${TOOLS} decisions --all`] : []),
    ...(loaded.problems.length ? [`${TOOLS} check --only decisions  — ${loaded.problems.length} problems in the records`] : []),
  ]
  return {
    count: chosen.length,
    decisions: chosen.map(({decision, why}) => ({
      id: decision.id,
      title: decision.title,
      kind: decision.kind,
      ...(decision.status === 'accepted' ? {} : {status: decision.status}),
      decision: clip(decision.summary, decisionSummaryLength),
      file: shownPath(decision, from),
      ...(why.length ? {why: why.join('; ')} : {}),
    })),
    ...(loaded.warnings.length
      ? {warnings: loaded.warnings.slice(0, gateProblemLimit).map(warning => `${warning.file ?? ''}: ${warning.message}`)}
      : {}),
    next,
  }
}
