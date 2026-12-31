import {lstat, readFile, realpath} from 'node:fs/promises'
import path from 'node:path'
import {parseJson, withoutBom} from './json/parse.js'
import type {ExtractorRequest, Entity, Relationship, Extraction, Json, DomainSchema} from './types.js'
import type {Toolchain} from './toolchain.js'
import type {WorkerExtractorId} from './ids.js'
import {MAX_INPUT_FILE_BYTES} from './constants.js'

/**
 * The examined revision's own files, read as the request's reader reads them (the SDK's `Request`, which is one): by
 * project-relative, `/`-separated paths, only those the revision lists or the definition declares as build outputs,
 * within the declared scope, and never through a link. The helper imports no SDK code, so whoever reads a project
 * gives it one.
 */
export interface RevisionReader {
  /** The revision's own files in the project, within the scope. */
  files: () => string[]
  /** Whether `relative` is a file or folder of the revision; it throws for a path outside the scope or through a link. */
  exists: (relative: string) => boolean
  /** Whether `relative` is a folder of the revision; it throws for a path outside the scope or through a link. */
  isDir: (relative: string) => boolean
  /** The UTF-8 text of `relative`, a file of the revision; it throws for one the reader refuses or can't read. */
  readText: (relative: string) => string
}

/** Invocation inputs and installed compiler tools shared by TypeScript extractor helpers. */
export interface ExtractorContext {
  /** The extractor this helper runs, from its invocation: the definition may name it through a command. */
  extractor: WorkerExtractorId
  input: ExtractorRequest
  /**
   * The request as the runner sent it, when the helper has it: repository-relative, with the revision's listing, its
   * declared scope and build outputs and any link-free copy. A reader of the revision's files reads through it, as the
   * SDK's `Request` reads; `input` is the helper's narrower view, rooted at the project.
   */
  request?: ExtractorRequest | undefined
  files: string[]
  /** Where the repository's own installed packages (its compiler) are resolved. */
  toolchain: Toolchain
  /**
   * Of a grouped definition's `inputs.tsconfigs`, the one to read alone, as the definition writes it (the helper's
   * `--only`): the native CLI reads a group one package at a time when it runs out of memory read together.
   */
  only?: string | undefined
}

export function stringInput(context: ExtractorContext, key: string, fallback?: string): string {
  const value = context.input.projection.definition.inputs?.[key] ?? fallback
  if (typeof value !== 'string' || !value.trim()) throw new Error(`inputs.${key} must be a nonempty string`)
  return value
}

/** The directory holding the examined revision; the helper always runs on one. */
export function repositoryRoot(context: ExtractorContext): string {
  const root = context.input.repository.root
  if (root === undefined) throw new Error('The TypeScript helper needs the revision on disk (repository.root)')
  return root
}

export async function sourcePath(context: ExtractorContext, relative: string): Promise<string> {
  if (path.isAbsolute(relative) || relative.split(/[\\/]/u).includes('..')) {
    throw new Error(`Path must stay within the repository: ${relative}`)
  }
  const root = await realpath(repositoryRoot(context))
  const target = path.resolve(root, relative)
  let cursor = root
  for (const segment of path.relative(root, target).split(path.sep).filter(Boolean)) {
    cursor = path.join(cursor, segment)
    if ((await lstat(cursor)).isSymbolicLink()) throw new Error(`Extractor input may not traverse symlinks: ${relative}`)
  }
  return target
}

/**
 * The real path of a repository-relative input, following symlinks only while
 * they stay inside the repository: a workspace link such as
 * `node_modules/@scope/package` → `packages/package` resolves to its target, and
 * a link whose target leaves the root is rejected. Missing segments throw `ENOENT`.
 */
export async function containedPath(context: ExtractorContext, relative: string): Promise<string> {
  return containedIn(await realpath(repositoryRoot(context)), relative)
}

/** Refuses `relative` unless it names a path inside the repository, as written: not absolute, and no `..`. */
export function requireContained(relative: string): void {
  if (path.isAbsolute(relative) || relative.split(/[\\/]/u).includes('..')) {
    throw new Error(`Path must stay within the repository: ${relative}`)
  }
}

/**
 * `containedPath` under another real directory, such as the repository checkout
 * whose installed packages the compiler reads: symlinks are followed only while
 * they stay inside `root`.
 */
export async function containedIn(root: string, relative: string): Promise<string> {
  requireContained(relative)
  const inside = (file: string) => {
    const offset = path.relative(root, file)
    return offset === '' || (offset !== '..' && !offset.startsWith(`..${path.sep}`) && !path.isAbsolute(offset))
  }
  let cursor = root
  for (const segment of relative.split(/[\\/]/u).filter(part => part !== '' && part !== '.')) {
    cursor = path.join(cursor, segment)
    if ((await lstat(cursor)).isSymbolicLink()) {
      cursor = await realpath(cursor)
      if (!inside(cursor)) throw new Error(`Extractor input may not traverse symlinks that leave the repository: ${relative}`)
    }
  }
  return cursor
}

export async function readSource(context: ExtractorContext, relative: string): Promise<string> {
  const file = await sourcePath(context, relative)
  const stat = await lstat(file)
  if (!stat.isFile() || stat.size > MAX_INPUT_FILE_BYTES) throw new Error(`Input must be a regular file under 32 MiB: ${relative}`)
  return readFile(file, 'utf8')
}

export async function readJson(context: ExtractorContext, relative: string): Promise<unknown> {
  try {
    return parseJson(withoutBom(await readSource(context, relative)))
  } catch (error) {
    throw new Error(`Cannot read JSON input ${relative}: ${error instanceof Error ? error.message : String(error)}`, {cause: error})
  }
}

/** Create a protocol extraction from its schema, entities, relationships, and optional metadata. */
export function extraction(
  schema: DomainSchema,
  entities: Entity[],
  relationships: Relationship[] = [],
  metadata?: Record<string, Json>,
): Extraction {
  return {protocolVersion: 0, schema, entities, relationships, ...(metadata ? {metadata} : {})}
}

/** Whether `value` is an array of strings. */
export function strings(value: unknown): value is string[] {
  return Array.isArray(value) && value.every(item => typeof item === 'string')
}

export function record(value: unknown, label: string): Record<string, unknown> {
  if (typeof value !== 'object' || value === null || Array.isArray(value)) throw new Error(`${label} must be an object`)
  return value as Record<string, unknown>
}

/** Compiles a `*`, `**` and `?` path glob against repository-relative posix paths. */
export function glob(pattern: string): RegExp {
  let source = ''
  for (let index = 0; index < pattern.length; index++) {
    const character = pattern[index]!
    if (character === '*' && pattern[index + 1] === '*') {
      index++
      if (pattern[index + 1] === '/') {
        index++
        source += '(?:.*/)?'
      } else source += '.*'
    } else if (character === '*') source += '[^/]*'
    else if (character === '?') source += '[^/]'
    else source += character.replace(/[\\^$.*+?()[\]{}|]/gu, '\\$&')
  }
  return new RegExp(`^${source}$`)
}
