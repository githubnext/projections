// The scheduled removals (.deprecations.yaml): everything deprecated that still ships, and the release it must be gone
// by (docs/maintainers/scheduled-removals.md). `tools version` refuses to bump to that release while the entry
// remains, and the version check fails a release that has one (overdueDeprecations); the `deprecations` gate checks the
// file against its schema, that each entry's locations still match, and that every deprecation marker in code names an
// entry (deprecationProblems).
import {existsSync, statSync} from 'node:fs'
import {join} from 'node:path'
import {Value} from 'typebox/value'
import {isNode, isSeq, LineCounter, parseDocument} from 'yaml'
import {deprecationMarkers, markerReference} from './deprecation-markers.ts'
import {isRecord} from './guards.ts'
import type {Problem} from './problems.ts'
import type {VersionProblem} from './release.ts'
import {globToRegExp, readText, walk, workspaceRoot} from './repo.ts'

export const deprecationsFile = '.deprecations.yaml'
/** The file's schema, generated from packages/schemas/src/repository/tooling.ts (DeprecationsSchema). */
export const deprecationsSchema = 'packages/schemas/internal/deprecations.json'

/** Where a deprecated thing lives: a path or glob that must match, or one a file it matches must contain text in. */
export type Location = string | {path: string; contains: string}

export interface Deprecation {
  id: string
  kind: string
  what: string
  replacement: string
  deprecated: string
  remove: string
  locations: Location[]
  note?: string
  decision?: string
  issue?: number
}

/** An entry as the file has it, with the line it starts on, and whether it passed the schema. */
interface Entry {
  value: unknown
  line: number | undefined
  valid: boolean
}

interface Ledger {
  entries: Entry[]
  problems: Problem[]
}

/** A release version's MAJOR, MINOR and PATCH: `0.16.0-beta.1` is [0, 16, 0], so its prereleases count as it. */
function core(version: string): [number, number, number] | undefined {
  const match = /^(\d+)\.(\d+)\.(\d+)/u.exec(version)
  return match ? [Number(match[1]), Number(match[2]), Number(match[3])] : undefined
}

/** Compares two versions' MAJOR.MINOR.PATCH: negative when `a` is earlier, zero when they're the same release. */
function compareCores(a: [number, number, number], b: [number, number, number]): number {
  return a[0] - b[0] || a[1] - b[1] || a[2] - b[2]
}

const isLocation = (value: unknown): value is Location =>
  typeof value === 'string' || (isRecord(value) && typeof value.path === 'string' && typeof value.contains === 'string')

const isDeprecation = (value: unknown): value is Deprecation =>
  isRecord(value) &&
  typeof value.id === 'string' &&
  typeof value.remove === 'string' &&
  Array.isArray(value.locations) &&
  value.locations.every(location => isLocation(location))

/** A location's path or glob. */
const pathOf = (location: Location) => (typeof location === 'string' ? location : location.path)

/** The schema `root` has, else this workspace's own (a test repository has none of its own). */
function schemaFor(root: string): object | undefined {
  const text = readText(root, deprecationsSchema) ?? readText(workspaceRoot, deprecationsSchema)
  const parsed: unknown = text === undefined ? undefined : JSON.parse(text)
  if (isRecord(parsed)) return parsed
  else return undefined
}

/** The file's entries, each with its line and whether the schema accepts it, and what is wrong with the file. */
function readLedger(root: string): Ledger {
  const text = readText(root, deprecationsFile)
  if (text === undefined) {
    return {
      entries: [],
      problems: [
        {
          file: deprecationsFile,
          line: undefined,
          message: `${deprecationsFile} is missing or can't be read, so no schedule can be checked: restore it, with \`deprecations: []\` when nothing is scheduled`,
        },
      ],
    }
  }
  const counter = new LineCounter()
  const document = parseDocument(text, {lineCounter: counter})
  if (document.errors.length) {
    return {
      entries: [],
      problems: document.errors.map(error => ({file: deprecationsFile, line: error.linePos?.[0].line, message: error.message})),
    }
  }
  const data: unknown = document.toJS()
  const items = isRecord(data) && Array.isArray(data.deprecations) ? (data.deprecations as unknown[]) : []
  const list = document.get('deprecations', true)
  const lineOf = (index: number): number | undefined => {
    const item: unknown = isSeq(list) ? list.items[index] : undefined
    const start = isNode(item) ? item.range?.[0] : undefined
    return start === undefined ? undefined : counter.linePos(start).line
  }
  const entries: Entry[] = items.map((value, index) => ({value, line: lineOf(index), valid: true}))
  const problems: Problem[] = []
  const schema = schemaFor(root)
  if (schema) {
    for (const error of Value.Errors(schema, data)) {
      const position = /^\/deprecations\/(\d+)/u.exec(error.instancePath)?.[1]
      const entry = position === undefined ? undefined : entries[Number(position)]
      if (entry) entry.valid = false
      problems.push({
        file: deprecationsFile,
        line: entry?.line,
        message: `${error.instancePath || 'The file'} ${error.message} (${deprecationsSchema})`,
      })
    }
  }
  return {entries, problems}
}

/**
 * Each entry due by `version`, as a problem at its entry: its `remove` is `version`'s release (its prereleases
 * included) or an earlier one. A file that doesn't parse or match its schema is a problem too, since its schedule
 * can't be read. None for a version that isn't a release version.
 */
export function overdueDeprecations(root: string, version: string): VersionProblem[] {
  const release = core(version)
  if (!release) return []
  const ledger = readLedger(root)
  const unreadable = ledger.problems.map(({line, message}) => ({
    file: deprecationsFile,
    ...(line === undefined ? {} : {line}),
    message: `${version}'s scheduled removals can't be read: ${message}`,
  }))
  return [
    ...unreadable,
    ...ledger.entries.flatMap(({value, line}) => {
      if (!isDeprecation(value)) return []
      const due = core(value.remove)
      if (!due || compareCores(due, release) > 0) return []
      return [
        {
          file: deprecationsFile,
          ...(line === undefined ? {} : {line}),
          message: `${value.id} must be gone by ${value.remove}, so ${version} can't ship with it: remove it (${value.locations.map(location => pathOf(location)).join(', ')}) and delete its entry`,
        },
      ]
    }),
  ]
}

/** Whether a location's path is a glob. */
const isGlob = (path: string) => /[*?]/u.test(path)

/** The directory a glob's matches are under: its segments before the first with a glob character. */
function globBase(glob: string): string {
  const segments = glob.split('/')
  const literal = segments.slice(
    0,
    segments.findIndex(segment => isGlob(segment)),
  )
  return literal.length ? literal.join('/') : '.'
}

/** The directories `files` are in, under `base`, and theirs. */
function directoriesOf(files: readonly string[], base: string): string[] {
  const directories = new Set<string>()
  for (const file of files) {
    for (let slash = file.lastIndexOf('/'); slash > 0; slash = file.lastIndexOf('/', slash - 1)) {
      const directory = file.slice(0, slash)
      if (base !== '.' && !directory.startsWith(`${base}/`)) break
      directories.add(directory)
    }
  }
  return [...directories]
}

/** The files and directories a glob matches, or the path itself when it isn't one and exists. */
function matched(root: string, path: string): string[] {
  if (isGlob(path)) {
    const pattern = globToRegExp(path)
    const base = globBase(path)
    const files = walk(root, base)
    return [...files, ...directoriesOf(files, base)].filter(candidate => pattern.test(candidate))
  } else if (existsSync(join(root, path))) return [path]
  else return []
}

/** What is wrong with one location: it matches nothing, or no file it matches contains its text. */
function locationProblem(root: string, location: Location): string | undefined {
  const path = pathOf(location)
  const files = matched(root, path)
  if (!files.length) return `${path} matches nothing`
  if (typeof location === 'string') return undefined
  const contains = (file: string) => statSync(join(root, file)).isFile() && readText(root, file)?.includes(location.contains)
  if (files.some(file => contains(file))) return undefined
  else return `${path} doesn't contain ${location.contains}`
}

/** What is wrong with the entries the schema accepted: a repeated ID, a removal no later than the deprecation, a stale location. */
function entryProblems(root: string, entries: readonly Entry[]): Problem[] {
  const problems: Problem[] = []
  const seen = new Set<string>()
  for (const {value, line, valid} of entries) {
    if (!valid || !isDeprecation(value)) continue
    const at = (message: string) => problems.push({file: deprecationsFile, line, message})
    if (seen.has(value.id)) at(`${value.id} is listed twice: give each entry its own ID`)
    seen.add(value.id)
    const deprecated = core(value.deprecated)
    const remove = core(value.remove)
    if (deprecated && remove && compareCores(remove, deprecated) <= 0) {
      at(`${value.id} is removed by ${value.remove}, which isn't later than ${value.deprecated}, the release that deprecated it`)
    }
    for (const location of value.locations) {
      const problem = locationProblem(root, location)
      if (problem) {
        at(`${value.id}: ${problem}. If it's removed, delete this entry; if it moved, update its locations`)
      }
    }
  }
  return problems
}

/**
 * Everything wrong with the scheduled removals: the file against its schema, its entries (unique IDs, a removal later
 * than the deprecation, locations that still match), and each deprecation marker in `packages/` that names no entry.
 */
export function deprecationProblems(root: string): Problem[] {
  const {entries, problems} = readLedger(root)
  problems.push(...entryProblems(root, entries))
  const ids = new Set(entries.flatMap(({value}) => (isDeprecation(value) ? [value.id] : [])))
  for (const marker of deprecationMarkers(root)) {
    if (marker.id === undefined) {
      problems.push({
        file: marker.file,
        line: marker.line,
        message: `This deprecation marker names no entry in ${deprecationsFile}: add one there and name it in the marker's text, ${markerReference('<id>')}`,
      })
    } else if (!ids.has(marker.id)) {
      problems.push({
        file: marker.file,
        line: marker.line,
        message: `This deprecation marker names ${marker.id}, which ${deprecationsFile} doesn't list: add its entry, or name the right one`,
      })
    }
  }
  return problems
}
