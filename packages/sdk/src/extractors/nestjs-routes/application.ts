// The applications a repository bootstraps and what configures their routes: each file that calls `NestFactory.create`
// is an application's bootstrap file, and the `setGlobalPrefix` and `enableVersioning` calls in its directory give every
// route of its controllers its global prefix and versioning, except the calls `notOnAnApplication` proves configure none.
import {CONFIGURES} from './constants.ts'
import {versionsOf, type Nest, type Versions} from './controllers.ts'
import {method, receiver, type Call, type Scanned} from './scan.ts'
import {asStr, type Expr, property, written} from './syntax.ts'

/** A global prefix: the prefix, the routes it leaves out and the exclusions that couldn't be read, as written. */
export interface GlobalPrefix {
  readonly prefix: string
  readonly exclude: readonly Exclusion[]
  readonly unread: readonly string[]
}

/** A route the global prefix leaves out: its path, and its request method unless it is every method. */
export interface Exclusion {
  readonly path: string
  readonly method: string | undefined
}

/** How an application versions its routes. */
export interface Versioning {
  /** `URI`, `HEADER`, `MEDIA_TYPE` or `CUSTOM`, as `VersioningType` names them. */
  readonly kind: string
  /** A URI version's prefix: `v` unless `prefix` sets another, empty for `prefix: false`. */
  readonly prefix: string
  /** The `defaultVersion` a controller without a version of its own has. */
  readonly default: Versions | undefined
  /** The header (`HEADER`) or media type key (`MEDIA_TYPE`) that carries a request's version. */
  readonly carrier: string | undefined
}

/** Whether a route's version is a segment of its path. */
export function inPath(versioning: Versioning): boolean {
  return versioning.kind === 'URI'
}

/** Why some configuration can't be told, and what in the source says so, as written. */
export interface Unread {
  readonly reason: string
  readonly text: string
}

/**
 * A setting of an application: absent (NestJS's default), read, or set by something the source doesn't show, which a
 * route depending on it can't be told without.
 */
export type Setting<T> = {readonly absent: true} | {readonly known: T} | {readonly unknown: Unread}

/** An absent setting. */
export const ABSENT: Setting<never> = Object.freeze({absent: true})

/** The setting, when it is read. */
export function known<T>(setting: Setting<T>): T | undefined {
  return 'known' in setting ? setting.known : undefined
}

/** Why the setting can't be told, when it can't. */
export function unknown<T>(setting: Setting<T>): Unread | undefined {
  return 'unknown' in setting ? setting.unknown : undefined
}

/**
 * An application: its directory, its bootstrap files, the global prefix and versioning they set, and whether the paths
 * `RouterModule` gives its modules can all be told.
 */
export interface Application {
  /** Its directory: its bootstrap file's `src` folder's parent, else the file's own (empty at the project's root). */
  readonly root: string
  /** The files that call `NestFactory.create` in it; none for the one application of a project without any. */
  readonly bootstraps: string[]
  prefix: Setting<GlobalPrefix>
  versioning: Setting<Versioning>
  /** Why the paths `RouterModule.register` gives its modules can't all be told, when they can't. */
  modules: Unread | undefined
}

/** An application at `root`, without configuration. */
export function application(root: string): Application {
  return {root, bootstraps: [], prefix: ABSENT, versioning: ABSENT, modules: undefined}
}

/** Why `of`'s routes can't be told, when its global prefix, versioning or module paths can't. */
export function applicationUnknown(of: Application): Unread | undefined {
  return unknown(of.prefix) ?? unknown(of.versioning) ?? of.modules
}

/** Whether `file` is in `of`'s directory. */
export function holds(of: Application, file: string): boolean {
  return !of.root || (file.startsWith(of.root) && file.slice(of.root.length).startsWith('/'))
}

/** The directory of `file`, `""` at the root. */
function parent(file: string): string {
  const slash = file.lastIndexOf('/')
  return slash < 0 ? '' : file.slice(0, slash)
}

/**
 * The directory of the application whose bootstrap file is `file`: the parent of the last `src` directory on its path
 * (`server` for `server/src/workers/api.ts`), as a NestJS application keeps its sources in `src`; else the file's own.
 */
export function root(file: string): string {
  const directory = parent(file)
  const directories = directory.split('/')
  const at = directories.lastIndexOf('src')
  return at < 0 ? directory : directories.slice(0, at).join('/')
}

/** The index of the application `file` belongs to: the one with the deepest directory that holds it, the last of those. */
export function owner(applications: readonly Application[], file: string): number | undefined {
  let found: number | undefined
  let deepest = -1
  for (const [index, candidate] of applications.entries()) {
    const depth = Buffer.byteLength(candidate.root)
    if (holds(candidate, file) && depth >= deepest) {
      found = index
      deepest = depth
    }
  }
  return found
}

/**
 * Whether `call` bootstraps an application: `create` on what `core`, its file's names for `@nestjs/core`'s exports, says
 * is `NestFactory`.
 */
export function bootstraps(call: Call, core: Nest): boolean {
  return method(call) === 'create' && core.export(receiver(call)) === 'NestFactory'
}

/**
 * Whether `call`, one of `file`'s, is a `setGlobalPrefix` or `enableVersioning` call proven to configure no
 * application: inside an implementation of the method it calls, on that implementation's own object (`this.…` or
 * `super`), forwarding it, as NestJS's own `setGlobalPrefix(prefix) { this.config.setGlobalPrefix(prefix) }` does. A
 * same-named helper's call on anything else (`function setGlobalPrefix(app) { app.setGlobalPrefix('api') }`) may be on
 * an application.
 */
export function notOnAnApplication(file: Scanned, call: Call): boolean {
  const on = receiver(call)
  const own = ['this', 'super'].some(object => on === object || on.startsWith(`${object}.`))
  const name = method(call)
  return (
    own &&
    CONFIGURES.includes(name) &&
    file.functions.some(declared => declared.name === name && declared.body.start <= call.at && call.at < declared.body.end)
  )
}

/** The last name of a member written as `VersioningType.URI` or `RequestMethod.GET`. */
function memberName(text: string): string {
  return text.slice(text.lastIndexOf('.') + 1)
}

/** The global prefix a `setGlobalPrefix` call sets, or why it can't be read. */
export function globalPrefix(call: Call): {readonly read: GlobalPrefix} | {readonly unread: string} {
  const prefix = call.arguments[0]
  if (prefix?.kind !== 'str') return {unread: 'the global prefix is computed'}
  const [exclude, unread] = exclusions(call)
  return {read: {prefix: prefix.value, exclude, unread}}
}

/**
 * The routes a `setGlobalPrefix` call's options leave out, whatever its prefix (which `inputs.globalPrefix` may supply),
 * and those that can't be read, as written.
 */
export function exclusions(call: Call): [Exclusion[], string[]] {
  const exclude: Exclusion[] = []
  const unread: string[] = []
  const options = call.arguments[1]
  if (options === undefined) return [exclude, unread]
  const excluded = property(options, 'exclude')
  if ('unknown' in excluded) unread.push(excluded.unknown)
  else if (excluded.found?.kind === 'array') {
    for (const item of excluded.found.items) {
      const read = exclusion(item)
      if (read) exclude.push(read)
      else unread.push(written(item))
    }
  } else if (excluded.found !== undefined) unread.push(written(excluded.found))
  return [exclude, unread]
}

/** An `exclude` entry: a path, or `{path, method: RequestMethod.X}`. */
function exclusion(item: Expr): Exclusion | undefined {
  if (item.kind === 'str') return {path: item.value, method: undefined}
  const path = property(item, 'path')
  const found = 'found' in path ? asStr(path.found) : undefined
  if (found === undefined) return undefined
  const requestMethod = property(item, 'method')
  if ('unknown' in requestMethod) return undefined
  const value = requestMethod.found
  if (value === undefined) return {path: found, method: undefined}
  else if (value.kind === 'other' && memberName(value.text) === 'ALL') return {path: found, method: undefined}
  else if (value.kind === 'other' && value.text.includes('RequestMethod.')) return {path: found, method: memberName(value.text)}
  else return undefined
}

/** The versioning types `VersioningType` names. */
const VERSIONING_TYPES = ['URI', 'HEADER', 'MEDIA_TYPE', 'CUSTOM']

/** The versioning an `enableVersioning` call turns on (URI versioning without options), or why it can't be read. */
export function versioning(call: Call): {readonly read: Versioning} | {readonly unread: string} {
  const options = call.arguments[0]
  if (options === undefined) return {read: {kind: 'URI', prefix: 'v', default: undefined, carrier: undefined}}
  const type = property(options, 'type')
  const kind = 'found' in type && type.found?.kind === 'other' ? memberName(type.found.text) : undefined
  if (kind === undefined || !VERSIONING_TYPES.includes(kind)) return {unread: 'the versioning type is computed'}
  const prefixed = property(options, 'prefix')
  let prefix: string
  if ('unknown' in prefixed) return {unread: 'the version prefix is computed'}
  else if (prefixed.found === undefined) prefix = 'v'
  else if (prefixed.found.kind === 'bool' && !prefixed.found.value) prefix = ''
  else if (prefixed.found.kind === 'str') prefix = prefixed.found.value
  else return {unread: 'the version prefix is computed'}
  const defaultVersion = property(options, 'defaultVersion')
  if ('unknown' in defaultVersion) return {unread: 'the default version is computed'}
  const versions = defaultVersion.found === undefined ? undefined : versionsOf(defaultVersion.found)
  return {read: {kind, prefix, default: versions, carrier: carrier(options)}}
}

/** The header or media type key that carries a request's version, as written when it isn't a string. */
function carrier(options: Expr): string | undefined {
  const text = (expr: Expr) => asStr(expr) ?? written(expr)
  const [header, key] = [property(options, 'header'), property(options, 'key')]
  if ('found' in header && header.found !== undefined) return text(header.found)
  else if ('found' in key && key.found !== undefined) return text(key.found)
  else if ('unknown' in header) return header.unknown
  else if ('unknown' in key) return key.unknown
  else return undefined
}

/**
 * Whether `path` (a route's path without its global prefix and version) matches an exclusion's, as path-to-regexp
 * matches it: `:name` matches one segment, and a last `*`, `*name` or `(.*)` everything after.
 */
export function excluded(exclude: readonly Exclusion[], path: string, requestMethod: string): boolean {
  return exclude.some(exclusion => (exclusion.method === undefined || exclusion.method === requestMethod) && matches(exclusion.path, path))
}

const segments = (path: string) => path.split('/').filter(Boolean)

function matches(pattern: string, path: string): boolean {
  const patterns = segments(pattern)
  const parts = segments(path)
  for (const [index, segment] of patterns.entries()) {
    const rest = index + 1 === patterns.length
    if (rest && (segment.startsWith('*') || segment.endsWith('(.*)'))) {
      const literal = segment.startsWith('*') ? '' : segment.replace(/(?:\(\.\*\))+$/u, '')
      return parts.length >= index && (!literal || (parts[index] !== undefined && parts[index].startsWith(literal)))
    }
    const part = parts[index]
    if (part === undefined) return false
    if (!segment.startsWith(':') && segment !== part) return false
  }
  return patterns.length === parts.length
}
