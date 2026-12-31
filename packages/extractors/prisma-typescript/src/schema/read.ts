// The Prisma 5–7 reader: the schema files a definition names (or every `.prisma` file), read together by the
// project's own Prisma, as prisma-schema selects them, with the spans the scanner finds in them.
import path from 'node:path'
import type {Diagnostic, Request} from '@githubnext/projections-sdk/extractor'
import {MAX_CONTRACT_BYTES} from '../constants.ts'
import {PrismaFailure} from '../failure.ts'
import {prisma8Schemas} from '../locate.ts'
import {revisionReader, revisionText, type ReadRevision} from '../revision.ts'
import {parseDatamodel, type Datamodel} from './dmmf.ts'
import {loadEngine, type SchemaEngine, type SchemaFiles} from './engine.ts'
import type {SchemaOptions} from './options.ts'
import {scan, type Spans} from './spans.ts'

/** What the reader reads of a run: the examined revision, the definition's inputs, and where packages are installed. */
export interface SchemaRequest {
  readonly root: string
  readonly files: readonly string[]
  readonly inputs: Readonly<Record<string, unknown>>
  readonly checkout?: string | undefined
  /**
   * The repository checkout, above which the project's Prisma is never resolved (`locatePrisma`): absent, `checkout`,
   * else `root`.
   */
  readonly checkoutRoot?: string | undefined
  /** Reads a file of the revision: the SDK request's reader (`revisionReader`); absent, files are read under `root`. */
  readonly read?: ReadRevision | undefined
  /**
   * Whether a path, relative to the project, is the revision's (the SDK request's `exists`): with it, a schema file named
   * above the project (`../shared/schema.prisma`), within the repository and the scope, is read through `read`.
   */
  readonly exists?: ((relative: string) => boolean) | undefined
}

/** What stages share: the data model the project's Prisma resolved, its provider, its files and their spans. */
export interface SchemaAnalysis {
  readonly datamodel: Datamodel
  /** The datasource's provider, as Prisma resolves it (`postgres` is `postgresql`), or `null` without one. */
  readonly provider: string | null
  readonly files: SchemaFiles
  readonly spans: Spans
  /** The project's `prisma` version. */
  readonly prisma: string
  /** How long loading the engine and reading the schema took, in milliseconds. */
  readonly timings: {readonly load: number; readonly read: number}
}

/** What the reader reads of an extractor request: from stdin, or from `fixtureRequest` in a test. */
export function schemaRequest(request: Request): SchemaRequest {
  return {
    root: request.root,
    files: request.files(),
    inputs: request.inputs,
    checkout: request.checkout,
    checkoutRoot: typeof request.repository.checkout === 'string' && request.repository.checkout ? request.repository.checkout : undefined,
    read: revisionReader(request),
    exists: relative => request.exists(relative),
  }
}

/** The schema files discovered without `inputs.schema` or `inputs.schemas`. */
export const DISCOVERED = '**/*.prisma'

function inside(relative: string): string {
  const segments = relative
    .replaceAll('\\', '/')
    .split('/')
    .filter(segment => segment !== '' && segment !== '.')
  if (relative.startsWith('/') || /^[A-Za-z]:/u.test(relative) || segments.includes('..')) {
    throw new Error(`Path must stay within the repository: ${relative}`)
  }
  return segments.join('/')
}

/** `relative` without `.` segments or a trailing `/`, `..` kept: whether it leaves the project is the SDK's to judge. */
function normalized(relative: string): string {
  return relative
    .replaceAll('\\', '/')
    .split('/')
    .filter(segment => segment !== '' && segment !== '.')
    .join('/')
}

/**
 * The revision's schema files, as prisma-schema selects them: each named file, each named folder's `.prisma` files
 * (nested ones included), or, with neither input, every `.prisma` file. A named path the revision lacks is left out,
 * and listed in `missing`.
 */
export function schemaFiles(request: SchemaRequest, options: SchemaOptions): {files: string[]; missing: string[]} {
  const named = options.schemas ?? (options.schema === undefined ? undefined : [options.schema])
  if (named === undefined) return {files: request.files.filter(file => file.endsWith('.prisma')).toSorted(), missing: [DISCOVERED]}
  const files: string[] = []
  const missing: string[] = []
  for (const entry of named) {
    const above = normalized(entry)
    if (request.exists !== undefined && (above === '..' || above.startsWith('../'))) {
      // A file above the project, as the built-in's SDK reads one: the request says whether it is the revision's.
      if (request.exists(above)) files.push(above)
      else missing.push(entry)
      continue
    }
    const relative = inside(entry)
    const prefix = relative === '' ? '' : `${relative}/`
    const folder = request.files.filter(file => file.startsWith(prefix) && file.endsWith('.prisma')).toSorted()
    if (request.files.includes(relative)) files.push(relative)
    else if (folder.length) files.push(...folder)
    else if (request.files.some(file => file.startsWith(prefix))) {
      throw new Error(`Prisma schema folder ${relative} contains no .prisma files`)
    } else missing.push(entry)
  }
  return {files: [...new Set(files)], missing}
}

/** Prisma's validation error, from the engine's JSON, as its message: the file, line and what is wrong. */
function validationError(error: unknown, label: string): PrismaFailure {
  const raw = error instanceof Error ? error.message : String(error)
  let message = raw
  try {
    const parsed: unknown = JSON.parse(raw)
    const text: unknown = typeof parsed === 'object' && parsed !== null ? Reflect.get(parsed, 'message') : undefined
    if (typeof text === 'string') message = text
  } catch {
    // The engine's message isn't JSON: keep it as it is.
  }
  return new PrismaFailure(`The project's ${label} rejects its schema: fix the first error it reports`, firstError(message), {
    cause: error,
  })
}

/** The first error in Prisma's report `message`: its text, at the file and line its first `-->` names. */
function firstError(message: string): Diagnostic {
  const [head = message] = message.replace(/^error: /u, '').split('\n', 1)
  const text = head.replace(/^Error validating: /u, '').trim() || message.trim()
  const at = location(message)
  if (at === undefined) return {message: text}
  else return {message: text, ...at}
}

/** The file and line of the first `-->  path:line` line in Prisma's report `message`, read without a regular expression. */
function location(message: string): {path: string; line: number} | undefined {
  const arrow = message.split('\n').find(line => line.trimStart().startsWith('-->'))
  if (arrow === undefined) return undefined
  const where = arrow.trimStart().slice('-->'.length).trim()
  const colon = where.lastIndexOf(':')
  const line = Number(where.slice(colon + 1))
  if (colon <= 0 || !Number.isInteger(line) || line < 1) return undefined
  else return {path: where.slice(0, colon), line}
}

/** The datasource's provider, as Prisma's configuration resolves it, else as the schema writes it. */
function provider(engine: SchemaEngine, files: SchemaFiles, spans: Spans): string | null {
  const field = (value: unknown, key: string): unknown =>
    typeof value === 'object' && value !== null ? Reflect.get(value, key) : undefined
  const parsed: unknown = JSON.parse(engine.getConfig(files))
  const datasources = field(field(parsed, 'config'), 'datasources')
  const active = field(Array.isArray(datasources) ? datasources[0] : undefined, 'activeProvider')
  return typeof active === 'string' ? active : (spans.provider ?? null)
}

/** The schema files `options` select (`schemaFiles`), read as text. */
export function readSchemaFiles(request: SchemaRequest, options: SchemaOptions): SchemaFiles {
  return schemaFiles(request, options).files.map(
    name => [name, revisionText(request.root, name, MAX_CONTRACT_BYTES, request.read)] as const,
  )
}

/**
 * The reader: the revision's schema, read by the project's Prisma, or `undefined` when it has no schema files.
 * `options` are the definition's inputs, parsed (`schemaOptions`); `given` is the engine to read with, else the
 * project's own. A Prisma 8 schema (`// use prisma-8`) is read from its contract instead (`extractProject`).
 */
export function read(request: SchemaRequest, options: SchemaOptions, given?: SchemaEngine): SchemaAnalysis | undefined {
  return readFiles(request, readSchemaFiles(request, options), given)
}

/** The reader over schema files already read (`readSchemaFiles`): `undefined` when there are none. */
export function readFiles(request: SchemaRequest, files: SchemaFiles, given?: SchemaEngine): SchemaAnalysis | undefined {
  if (!files.length) return undefined
  const [marked] = prisma8Schemas(files)
  if (marked !== undefined) {
    throw new Error(
      `${marked} is a Prisma 8 schema, which this reader doesn't read: read it from the contract Prisma emits from it, with @githubnext/projections-prisma (or extractProject)`,
    )
  }
  // Resolved from the first schema's folder in the checkout, up to the repository checkout: a workspace's own Prisma.
  const [[first] = ['']] = files
  const base = request.checkout ?? request.root
  const engine = given ?? loadEngine(path.join(base, path.dirname(first)), request.checkoutRoot ?? base)
  const started = performance.now()
  const label = `prisma ${engine.version}`
  let datamodel: Datamodel
  try {
    datamodel = parseDatamodel(engine.getDmmf(files), label)
  } catch (error) {
    throw validationError(error, label)
  }
  const spans = scan(files)
  return {
    datamodel,
    provider: provider(engine, files, spans),
    files,
    spans,
    prisma: engine.version,
    timings: {load: engine.loadMs, read: performance.now() - started},
  }
}
