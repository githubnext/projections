// Where a module specifier leads: a relative path, or one the nearest `tsconfig.json`'s `compilerOptions.paths` or
// `baseUrl` maps, to a TypeScript file of the revision. A package's specifier leads nowhere: its files aren't read.
import {INDEX_FILE, MAX_TSCONFIG_EXTENDS, MODULE_FILE, SCRIPT_EXTENSIONS, TSCONFIG, UNREAD_MODULE_FILES} from '../constants.ts'
import {sourceFile} from '../sources.ts'
import {pathOrder, plain} from './jsonc.ts'

/** A tsconfig's `compilerOptions.paths`: each pattern (`@app/*`) and its targets as written, and the directory of the tsconfig that sets them. */
interface PathMap {
  readonly patterns: readonly (readonly [string, readonly string[]])[]
  /** The directory of the tsconfig that sets them, which its targets are relative to without a `baseUrl`. */
  readonly directory: string
}

/** What a tsconfig maps module specifiers to. */
export interface Mapping {
  /** The `compilerOptions.paths` a tsconfig in the chain sets; `undefined` when none sets it. */
  readonly paths: PathMap | undefined
  /**
   * The `baseUrl` a tsconfig in the chain sets, project-relative: `null` when it leaves the project, so nothing it maps is
   * read; `undefined` when none sets it.
   */
  readonly baseUrl: string | null | undefined
}

const NO_MAPPING: Mapping = {paths: undefined, baseUrl: undefined}

/** What `earlier` maps, with each option `later` sets in place of its own, as TypeScript inherits them. */
function then(earlier: Mapping, later: Mapping): Mapping {
  return {paths: later.paths ?? earlier.paths, baseUrl: later.baseUrl === undefined ? earlier.baseUrl : later.baseUrl}
}

/** What a module specifier's path names: a TypeScript source file, a module that isn't read here, or nothing. */
type Named = {readonly source: string} | 'unread' | 'missing'

/** What module resolution reads: the revision's files, and its text. */
export interface Resolver {
  /** The revision's files. */
  readonly listed: ReadonlySet<string>
  /** A UTF-8 file of the revision, or `undefined` when it can't be read. */
  read(path: string): string | undefined
  /** The mapping of the tsconfig nearest each directory, once found. */
  readonly mappings: Map<string, Mapping | undefined>
  /** Each tsconfig read, with the `extends` budget it was read with. */
  readonly tsconfigs: Map<string, readonly [number, Mapping | undefined]>
}

/** The directory of a project-relative path: `""` for the project's own files. */
export function parent(path: string): string {
  const slash = path.lastIndexOf('/')
  return slash < 0 ? '' : path.slice(0, slash)
}

/** `relative` joined to `directory`, `.` and `..` resolved; `undefined` when it leaves the project. */
export function join(directory: string, relative: string): string | undefined {
  if (relative.startsWith('/')) return undefined
  const parts = directory.split('/').filter(Boolean)
  for (const part of relative.split(/[/\\]/u)) {
    if (part === '' || part === '.') continue
    else if (part === '..') {
      if (parts.pop() === undefined) return undefined
    } else parts.push(part)
  }
  return parts.join('/')
}

/**
 * The file the module specifier `specifier` in `file` names: a relative one, else one its tsconfig's
 * `compilerOptions.paths` (the pattern TypeScript picks: the one equal to it, else the longest prefix's) or `baseUrl`
 * maps. A package's isn't read.
 */
export function resolve(resolver: Resolver, file: string, specifier: string): string | undefined {
  const directory = parent(file)
  if (specifier === '.' || specifier === '..' || specifier.startsWith('./') || specifier.startsWith('../')) {
    const joined = join(directory, specifier)
    return joined === undefined ? undefined : read(source(resolver, joined))
  }
  const mapping = mappingOf(resolver, directory)
  if (!mapping) return undefined
  const candidates: string[] = []
  if (mapping.paths) {
    // Targets are relative to `baseUrl`, else to the tsconfig that sets them.
    const base = mapping.baseUrl === undefined ? mapping.paths.directory : mapping.baseUrl
    const best = bestPattern(mapping.paths.patterns, specifier)
    if (base !== null && best) {
      for (const target of best[1]) {
        const joined = join(base, target.replace('*', () => best[0]))
        if (joined !== undefined) candidates.push(joined)
      }
    }
  }
  if (typeof mapping.baseUrl === 'string') {
    const joined = join(mapping.baseUrl, specifier)
    if (joined !== undefined) candidates.push(joined)
  }
  // TypeScript stops at the first candidate that names a module, whether or not it's read here.
  for (const candidate of candidates) {
    const named = source(resolver, candidate)
    if (named !== 'missing') return read(named)
  }
  return undefined
}

/** The TypeScript source file `named` is, if it is one. */
const read = (named: Named) => (typeof named === 'object' ? named.source : undefined)

/**
 * What `base` names, as a module specifier's path: itself, its `.ts` for a `.js` path, with `MODULE_FILE` added, or a
 * folder's `INDEX_FILE`; a module that isn't read when it's another file, or one of `UNREAD_MODULE_FILES` comes before
 * the index.
 */
function source(resolver: Resolver, base: string): Named {
  const listed = (path: string) => resolver.listed.has(path) && sourceFile(path)
  if (listed(base)) return {source: base}
  const scripts = SCRIPT_EXTENSIONS.filter(([script]) => base.endsWith(script)).map(
    ([script, typescript]) => `${base.slice(0, -script.length)}${typescript}`,
  )
  const found = [...scripts, `${base}${MODULE_FILE}`].find(listed)
  if (found !== undefined) return {source: found}
  if (resolver.listed.has(base) || UNREAD_MODULE_FILES.some(suffix => resolver.listed.has(`${base}${suffix}`))) return 'unread'
  const index = `${base}${INDEX_FILE}`
  return listed(index) ? {source: index} : 'missing'
}

/** The mapping of the tsconfig nearest `directory`, in it or a directory above it. */
function mappingOf(resolver: Resolver, directory: string): Mapping | undefined {
  if (resolver.mappings.has(directory)) return resolver.mappings.get(directory)
  const path = directory ? `${directory}/${TSCONFIG}` : TSCONFIG
  let mapping: Mapping | undefined
  if (resolver.listed.has(path)) mapping = tsconfig(resolver, path, MAX_TSCONFIG_EXTENDS, new Set()) ?? NO_MAPPING
  else if (directory) mapping = mappingOf(resolver, parent(directory))
  resolver.mappings.set(directory, mapping)
  return mapping
}

/**
 * The `paths` and `baseUrl` the tsconfig at `path` sets or inherits through at most `budget` more `extends` within the
 * repository. Each is read once for the largest budget it's needed with, so a base many tsconfigs share is read once,
 * whatever the shape of their `extends`. A base already being read (a cycle) maps nothing.
 */
function tsconfig(resolver: Resolver, path: string, budget: number, reading: Set<string>): Mapping | undefined {
  const cached = resolver.tsconfigs.get(path)
  if (cached && cached[0] >= budget) return cached[1]
  if (reading.has(path)) return undefined
  reading.add(path)
  const mapping = readTsconfig(resolver, path, budget, reading)
  reading.delete(path)
  resolver.tsconfigs.set(path, [budget, mapping])
  return mapping
}

/** `value` as an object, if it is one. */
function objectOf(value: unknown): Record<string, unknown> | undefined {
  return typeof value === 'object' && value !== null && !Array.isArray(value) ? (value as Record<string, unknown>) : undefined
}

/** UTF-8 byte order, as a JSON object's keys sort when the built-in read them. */
const byBytes = (a: string, b: string) => Buffer.compare(Buffer.from(a), Buffer.from(b))

/** The bases a tsconfig's `extends` names. */
function basesOf(extended: unknown): string[] {
  if (typeof extended === 'string') return [extended]
  else if (Array.isArray(extended)) return extended.filter(base => typeof base === 'string')
  else return []
}

/** The tsconfig at `path`, read: what `tsconfig` returns. */
function readTsconfig(resolver: Resolver, path: string, budget: number, reading: Set<string>): Mapping | undefined {
  const text = resolver.read(path)
  if (text === undefined) return undefined
  const json = plain(text)
  let value: unknown
  try {
    value = JSON.parse(json)
  } catch {
    return undefined
  }
  const directory = parent(path)
  let mapping = NO_MAPPING
  const bases = basesOf(objectOf(value)?.extends)
  // A base outside the repository (a package's shared tsconfig) maps nothing of its own.
  for (const base of bases.filter(each => each.startsWith('.') && budget > 0)) {
    const joined = join(directory, base)
    if (joined === undefined) continue
    const inherited = tsconfig(resolver, joined.endsWith('.json') ? joined : `${joined}.json`, budget - 1, reading)
    if (inherited) mapping = then(mapping, inherited)
  }
  const options = objectOf(objectOf(value)?.compilerOptions)
  if (typeof options?.baseUrl === 'string') mapping = {...mapping, baseUrl: join(directory, options.baseUrl) ?? null}
  const paths = objectOf(options?.paths)
  if (paths) {
    const order = pathOrder(json)
    const position = (pattern: string) => {
      const at = order.indexOf(pattern)
      return at < 0 ? -1 : at
    }
    const patterns = Object.keys(paths)
      .toSorted(byBytes)
      .map((pattern): [string, string[]] => {
        const targets = paths[pattern]
        return [pattern, Array.isArray(targets) ? targets.filter(target => typeof target === 'string') : []]
      })
      .toSorted(([a], [b]) => position(a) - position(b))
    mapping = {...mapping, paths: {patterns, directory}}
  }
  return mapping
}

/**
 * The `paths` pattern TypeScript maps `specifier` by, and what its `*` stands for: the pattern equal to it, else the
 * first of those that match it with the longest prefix before their `*`. TypeScript tries only that pattern's targets.
 */
function bestPattern(
  patterns: readonly (readonly [string, readonly string[]])[],
  specifier: string,
): readonly [string, readonly string[]] | undefined {
  const equal = patterns.find(([pattern]) => pattern === specifier)
  if (equal) return ['', equal[1]]
  let best: [number, string, readonly string[]] | undefined
  const bytes = (text: string) => Buffer.byteLength(text)
  for (const [pattern, targets] of patterns) {
    const star = pattern.indexOf('*')
    if (star < 0) continue
    const [before, after] = [pattern.slice(0, star), pattern.slice(star + 1)]
    if (bytes(specifier) < bytes(before) + bytes(after)) continue
    if (!specifier.startsWith(before) || !specifier.slice(before.length).endsWith(after)) continue
    const matched = specifier.slice(before.length, specifier.length - after.length)
    if (best === undefined || bytes(before) > best[0]) best = [bytes(before), matched, targets]
  }
  return best && [best[1], best[2]]
}
