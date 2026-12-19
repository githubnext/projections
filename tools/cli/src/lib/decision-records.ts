// Decision records: the repository's settled decisions, invariants and principles, one Markdown file each under
// .decisions/ (see .decisions/README.md). This module reads a directory of them and checks them against each other;
// decision-format.ts reads one, and decisions.ts chooses the relevant ones and lists the invariants.
import {existsSync, readdirSync} from 'node:fs'
import {dirname, join, relative, resolve} from 'node:path'
import {decisionsDirectory, extraDecisionsVariable, readRecord, type Decision, type DecisionSource} from './decision-format.ts'
import type {Problem} from './problems.ts'
import {git, globToRegExp, posix} from './repo.ts'

const notRecords = new Set(['README.md'])

export interface LoadedDecisions {
  decisions: Decision[]
  problems: Problem[]
  /** Not failures: a `paths` glob that matches no tracked file. */
  warnings: Problem[]
}

/** The repository's own records, then any an embedding repository adds through `PROJECTIONS_EXTRA_DECISIONS`. */
export function decisionSources(root: string, env: NodeJS.ProcessEnv = process.env): DecisionSource[] {
  const own = {root: resolve(root), directory: decisionsDirectory}
  const extra = env[extraDecisionsVariable]
  if (!extra) return [own]
  const directory = resolve(env.INIT_CWD ?? process.cwd(), extra)
  const source = {root: dirname(directory), directory: posix(relative(dirname(directory), directory))}
  return source.root === own.root && source.directory === own.directory ? [own] : [own, source]
}

/** A record's path for people: relative to where they ran the command. */
export function shownPath(decision: Pick<Decision, 'file' | 'source'>, from: string): string {
  return posix(relative(from, join(decision.source.root, decision.file)))
}

/**
 * Every tracked file of a repository, as Git names them: NUL-separated, so a path git would quote (`app/café.ts`)
 * reaches glob matching as itself.
 */
export function trackedFiles(root: string): string[] {
  return (git(root, ['ls-files', '-z']) ?? '').split('\0').filter(Boolean)
}

type Find = (id: string) => Decision | undefined

/** The IDs from `current` back to `start` along `supersedes`, when `start` supersedes itself through them. */
function supersessionPath(start: string, current: string, find: Find, seen: Set<string>): string[] | undefined {
  for (const id of find(current)?.supersedes ?? []) {
    if (id === start) return [id]
    if (seen.has(id)) continue
    seen.add(id)
    const rest = supersessionPath(start, id, find, seen)
    if (rest) return [id, ...rest]
  }
  return undefined
}

/** Records that supersede themselves, directly or through others: none of them would remain in force. */
function cycleProblems(decisions: readonly Decision[], find: Find): Problem[] {
  return decisions.flatMap(decision => {
    const path = supersessionPath(decision.id, decision.id, find, new Set())
    if (!path) return []
    const cycle = [decision.id, ...path].join(' supersedes ')
    return [{file: decision.file, line: 1, message: `supersession cycle (${cycle}): a decision can't supersede itself`}]
  })
}

/** Checks across a source's records: unique IDs, supersession named on both sides, and no supersession cycles. */
function crossProblems(decisions: readonly Decision[]): Problem[] {
  const problems: Problem[] = []
  const byId = new Map<string, Decision[]>()
  for (const decision of decisions) byId.set(decision.id, [...(byId.get(decision.id) ?? []), decision])
  for (const [id, same] of byId) {
    if (same.length < 2) continue
    for (const decision of same) {
      problems.push({file: decision.file, line: 1, message: `ID ${id} is used by ${same.length} records; IDs are never reused`})
    }
  }
  const find = (id: string) => byId.get(id)?.[0]
  for (const decision of decisions) {
    for (const id of decision.supersedes) {
      const older = find(id)
      if (!older) problems.push({file: decision.file, line: 1, message: `supersedes ${id}, which doesn't exist`})
      else if (!older.supersededBy.includes(decision.id)) {
        problems.push({
          file: older.file,
          line: 1,
          message: `${decision.id} supersedes it, so its \`superseded_by\` must name ${decision.id}`,
        })
      }
    }
    for (const id of decision.supersededBy) {
      const newer = find(id)
      if (!newer) problems.push({file: decision.file, line: 1, message: `is superseded by ${id}, which doesn't exist`})
      else if (!newer.supersedes.includes(decision.id)) {
        problems.push({
          file: newer.file,
          line: 1,
          message: `${decision.id} names it in \`superseded_by\`, so its \`supersedes\` must name ${decision.id}`,
        })
      }
    }
  }
  return [...problems, ...cycleProblems(decisions, find)]
}

/** `links` that name a file in the repository (not a URL) must name one that exists, so a rename can't strand them. */
function linkProblems(source: DecisionSource, decisions: readonly Decision[]): Problem[] {
  return decisions.flatMap(decision =>
    decision.links
      .filter(link => !/^[a-z][a-z0-9+.-]*:/iu.test(link))
      .filter(link => !existsSync(join(source.root, link.replace(/#.*$/u, ''))))
      .map(link => ({file: decision.file, line: 1, message: `\`links\` names ${link}, which doesn't exist`})),
  )
}

/** Reads one source's records. */
export function loadSource(source: DecisionSource): LoadedDecisions {
  const directory = join(source.root, source.directory)
  if (!existsSync(directory)) return {decisions: [], problems: [], warnings: []}
  const names = readdirSync(directory, {withFileTypes: true})
    .filter(entry => entry.isFile() && entry.name.endsWith('.md') && !notRecords.has(entry.name))
    .map(entry => entry.name)
    .toSorted()
  const decisions: Decision[] = []
  const problems: Problem[] = []
  for (const name of names) {
    const read = readRecord(source, name)
    if (read.decision) decisions.push(read.decision)
    problems.push(...read.problems)
  }
  problems.push(...crossProblems(decisions), ...linkProblems(source, decisions))
  const tracked = decisions.some(decision => decision.paths.length) ? trackedFiles(source.root) : []
  const unmatched = decisions.flatMap(decision =>
    decision.paths.filter(glob => !tracked.some(path => globToRegExp(glob).test(path))).map(glob => ({decision, glob})),
  )
  // A path without wildcards names one file, so its absence means it moved; a glob that matches nothing may be waiting.
  const literal = (glob: string) => !/[*?]/u.test(glob)
  problems.push(
    ...unmatched
      .filter(({glob}) => literal(glob) && !existsSync(join(source.root, glob)))
      .map(({decision, glob}) => ({file: decision.file, line: 1, message: `\`paths\` names ${glob}, which doesn't exist`})),
  )
  const warnings = unmatched
    .filter(({glob}) => !literal(glob))
    .map(({decision, glob}) => ({file: decision.file, line: 1, message: `\`paths\` glob ${glob} matches no tracked file`}))
  return {decisions, problems, warnings}
}

/** Every source's records, with problems and warnings named by paths relative to `from`. */
export function loadDecisions(root: string, options: {env?: NodeJS.ProcessEnv; from?: string} = {}): LoadedDecisions {
  const from = options.from ?? root
  const loaded = decisionSources(root, options.env).map(source => {
    const result = loadSource(source)
    const relocate = (problem: Problem): Problem => ({...problem, file: problem.file && shownPath({file: problem.file, source}, from)})
    return {...result, problems: result.problems.map(relocate), warnings: result.warnings.map(relocate)}
  })
  return {
    decisions: loaded.flatMap(result => result.decisions),
    problems: loaded.flatMap(result => result.problems),
    warnings: loaded.flatMap(result => result.warnings),
  }
}
