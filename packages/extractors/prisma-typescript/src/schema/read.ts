// The Prisma 5–7 reader: the schema files a definition names (or every `.prisma` file), read together by the
// project's own Prisma, as prisma-schema selects them, with the spans the scanner finds in them.
import {lstatSync, readFileSync} from 'node:fs'
import path from 'node:path'
import {MAX_CONTRACT_BYTES} from '../constants.ts'
import {parseDatamodel, type Datamodel} from './dmmf.ts'
import {loadEngine, type SchemaEngine, type SchemaFiles} from './engine.ts'
import {scan, type Spans} from './spans.ts'

/** What the reader reads of a run: the examined revision, the definition's inputs, and where packages are installed. */
export interface SchemaRequest {
  readonly root: string
  readonly files: readonly string[]
  readonly inputs: Readonly<Record<string, unknown>>
  readonly checkout?: string | undefined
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

function selected(inputs: Readonly<Record<string, unknown>>): string[] | undefined {
  const value = inputs.schemas ?? inputs.schema
  if (value === undefined) return undefined
  const list = typeof value === 'string' ? [value] : value
  if (!Array.isArray(list) || !list.every(item => typeof item === 'string')) throw new Error('Prisma schemas must be paths')
  if (!list.length) throw new Error('Prisma requires inputs.schema, inputs.schemas, or repository .prisma files')
  return list
}

/**
 * The revision's schema files, as prisma-schema selects them: each named file, each named folder's `.prisma` files
 * (nested ones included), or, with neither input, every `.prisma` file. A named path the revision lacks is left out,
 * and listed in `missing`.
 */
export function schemaFiles(request: SchemaRequest): {files: string[]; missing: string[]} {
  const named = selected(request.inputs)
  if (named === undefined) return {files: request.files.filter(file => file.endsWith('.prisma')).toSorted(), missing: [DISCOVERED]}
  const files: string[] = []
  const missing: string[] = []
  for (const entry of named) {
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

function readText(root: string, relative: string): string {
  const file = path.join(root, relative)
  const stat = lstatSync(file)
  if (!stat.isFile() || stat.size > MAX_CONTRACT_BYTES) {
    throw new Error(`${relative} must be a regular file of at most ${MAX_CONTRACT_BYTES} bytes`)
  }
  return readFileSync(file, 'utf8')
}

/** Prisma's validation error, from the engine's JSON, as its message: the file, line and what is wrong. */
function validationError(error: unknown, label: string): Error {
  const raw = error instanceof Error ? error.message : String(error)
  let message = raw
  try {
    const parsed: unknown = JSON.parse(raw)
    const text: unknown = typeof parsed === 'object' && parsed !== null ? Reflect.get(parsed, 'message') : undefined
    if (typeof text === 'string') message = text
  } catch {
    // The engine's message isn't JSON: keep it as it is.
  }
  return new Error(`Invalid Prisma schema (${label}): ${message.replace(/^error: /u, '')}`, {cause: error})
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

/** The reader: the revision's schema, read by the project's Prisma, or `undefined` when it has no schema files. */
export function read(request: SchemaRequest, given?: SchemaEngine): SchemaAnalysis | undefined {
  const {files: names} = schemaFiles(request)
  if (!names.length) return undefined
  const engine = given ?? loadEngine(request.checkout ?? request.root)
  const started = performance.now()
  const files: SchemaFiles = names.map(name => [name, readText(request.root, name)] as const)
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
