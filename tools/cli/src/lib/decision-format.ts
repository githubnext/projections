// One decision record (.decisions/NNNN-short-slug.md): its format, and reading it with what is wrong with it.
// decision-records.ts reads a directory of them.
import {parse} from 'yaml'
import {bodyProblems, statementOf} from './decision-body.ts'
import {plain} from './markdown.ts'
import type {Problem} from './problems.ts'
import {readText} from './repo.ts'
import {decisionIdDigits} from '../constants.ts'

export const decisionsDirectory = '.decisions'
export const decisionStatuses = ['proposed', 'accepted', 'superseded'] as const
export const decisionKinds = ['decision', 'invariant', 'principle'] as const
export type DecisionStatus = (typeof decisionStatuses)[number]
export type DecisionKind = (typeof decisionKinds)[number]

/**
 * A repository that embeds this workspace adds its own records with this variable: the path of its `.decisions`
 * directory, relative to where npm ran. Its records' `paths` are relative to the directory holding it.
 */
export const extraDecisionsVariable = 'PROJECTIONS_EXTRA_DECISIONS'

const fileName = new RegExp(`^(\\d{${decisionIdDigits}})-[a-z0-9]+(?:-[a-z0-9]+)*\\.md$`, 'u')
const datePattern = /^\d{4}-\d{2}-\d{2}$/u

/** A YYYY-MM-DD date that exists: `Date` rolls 2026-02-30 over into March and can't read 2026-13-01 at all. */
function isCalendarDate(date: string): boolean {
  const time = new Date(`${date}T00:00:00Z`)
  return datePattern.test(date) && !Number.isNaN(time.getTime()) && time.toISOString().startsWith(date)
}

export interface DecisionSource {
  /** The repository the records belong to (absolute); their `paths` are relative to it. */
  root: string
  /** The records' directory, relative to `root`. */
  directory: string
}

export interface Decision {
  id: string
  title: string
  status: DecisionStatus
  kind: DecisionKind
  date: string
  supersedes: string[]
  supersededBy: string[]
  keywords: string[]
  paths: string[]
  links: string[]
  /** The first paragraph of its Decision section, as plain text. */
  summary: string
  /** The same paragraph as written, in Markdown. */
  statement: string
  body: string
  /** Relative to the source's root. */
  file: string
  source: DecisionSource
}

/** A front matter value as a list of strings: a scalar is a list of one, and IDs written as numbers are padded. */
function strings(value: unknown): string[] | undefined {
  if (value === undefined || value === null) return []
  const list: unknown[] = Array.isArray(value) ? value : [value]
  if (!list.every(item => typeof item === 'string' || typeof item === 'number')) return undefined
  return list.map(String)
}

/** An ID as its file names it: digits, zero-padded. YAML reads `id: 0007` as the number 7. */
function normalizeId(value: unknown): string | undefined {
  if (typeof value === 'number' && Number.isInteger(value)) return String(value).padStart(decisionIdDigits, '0')
  if (typeof value === 'string' && /^\d+$/u.test(value)) return value.padStart(decisionIdDigits, '0')
  return undefined
}

function frontMatter(text: string): {data: unknown; body: string; error?: string} {
  const normalized = text.replace(/^\uFEFF/u, '').replaceAll('\r\n', '\n')
  const match = /^---\n([\s\S]*?)\n---(?:\n|$)/u.exec(normalized)
  if (!match) return {data: undefined, body: normalized, error: 'has no front matter (a leading `---` block)'}
  try {
    return {data: parse(match[1] ?? '') as unknown, body: normalized.slice(match[0].length)}
  } catch (error) {
    return {
      data: undefined,
      body: normalized,
      error: `front matter is not valid YAML: ${error instanceof Error ? error.message : String(error)}`,
    }
  }
}

const isRecord = (value: unknown): value is Record<string, unknown> => typeof value === 'object' && value !== null && !Array.isArray(value)

/** Reads one record, with what is wrong with it. */
export function readRecord(source: DecisionSource, name: string): {decision?: Decision; problems: Problem[]} {
  const file = `${source.directory}/${name}`
  const problems: Problem[] = []
  const problem = (message: string, line = 1) => problems.push({file, line, message})
  const named = fileName.exec(name)
  if (!named) {
    problem(`is not named ${'N'.repeat(decisionIdDigits)}-short-slug.md (a ${decisionIdDigits}-digit ID, then lowercase words)`)
    return {problems}
  }
  const text = readText(source.root, file) ?? ''
  const {data, body, error} = frontMatter(text)
  if (error) {
    problem(error)
    return {problems}
  }
  if (!isRecord(data)) {
    problem('front matter is not a mapping of fields')
    return {problems}
  }
  const id = normalizeId(data.id)
  if (!id) problem('`id` is missing or not a number')
  else if (id !== named[1]) problem(`\`id\` ${id} differs from the file name's ${named[1] ?? ''}`)
  const title = typeof data.title === 'string' ? data.title.trim() : ''
  if (!title) problem('`title` is missing')
  const status = decisionStatuses.find(candidate => candidate === data.status)
  if (!status) problem(`\`status\` must be one of ${decisionStatuses.join(', ')}`)
  const kind = decisionKinds.find(candidate => candidate === data.kind)
  if (!kind) problem(`\`kind\` must be one of ${decisionKinds.join(', ')}`)
  // YAML's core schema, which `yaml` uses, reads a date as a string.
  const date = typeof data.date === 'string' ? data.date : ''
  if (!isCalendarDate(date)) problem('`date` must be a YYYY-MM-DD date that exists')
  const list = (key: 'supersedes' | 'superseded_by' | 'keywords' | 'paths' | 'links') => {
    const value = strings(data[key])
    if (!value) problem(`\`${key}\` must be a string or a list of strings`)
    return value ?? []
  }
  const lists = {
    supersedes: list('supersedes'),
    superseded_by: list('superseded_by'),
    keywords: list('keywords'),
    paths: list('paths'),
    links: list('links'),
  }
  if (!lists.keywords.length) problem('`keywords` is empty: list the words someone would search for, synonyms and related terms included')
  const ids = (key: 'supersedes' | 'superseded_by') =>
    lists[key].map(value => {
      const normalized = normalizeId(value)
      if (!normalized) problem(`\`${key}\` holds ${value}, which is not an ID`)
      return normalized ?? value
    })
  const supersedes = ids('supersedes')
  const supersededBy = ids('superseded_by')
  if (status === 'superseded' && !supersededBy.length) problem('is superseded but names no `superseded_by`')
  if (status !== 'superseded' && supersededBy.length) problem(`names \`superseded_by\` but its status is ${status ?? 'missing'}`)
  for (const message of bodyProblems(body)) problem(message)
  const statement = statementOf(body)
  if (problems.length || !id || !status || !kind) return {problems}
  return {
    decision: {
      id,
      title,
      status,
      kind,
      date,
      supersedes,
      supersededBy,
      keywords: lists.keywords,
      paths: lists.paths,
      links: lists.links,
      summary: plain(statement),
      statement,
      body,
      file,
      source,
    },
    problems,
  }
}
