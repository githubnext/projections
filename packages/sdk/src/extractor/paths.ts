// Paths in the examined revision: repository-relative paths that never leave the repository, and files read without
// following a symlink, as the Rust SDK's `paths`, the Python SDK's `_paths` and the Go SDK's do.
import {closeSync, constants, fstatSync, lstatSync, openSync, readSync} from 'node:fs'
import {join} from 'node:path'
import {READ_CHUNK_BYTES} from './constants.ts'

/** Whether `character` separates a path's segments: `\` only on Windows; elsewhere it is a character of a file's name. */
const separates = (character: string) => character === '/' || (process.platform === 'win32' && character === '\\')

/** `path`'s segments, split as `separates` splits them, without empty ones. */
const segments = (path: string) => path.split(process.platform === 'win32' ? /[\\/]/u : '/').filter(Boolean)

/** Whether `path` holds a NUL or starts at a root, or on Windows holds a `:` anywhere: a drive, or an alternate stream. */
const leavesAtOnce = (path: string) =>
  path.includes('\0') || (path !== '' && separates(path.charAt(0))) || (process.platform === 'win32' && path.includes(':'))

/**
 * `relative`, a path in the project `project` (repository-relative, `""` for the repository's root), as a
 * repository-relative `/`-separated path, joined lexically: `.` and empty segments drop, and each `..` climbs one
 * directory, out of the project if it must, but never out of the repository.
 */
export function repositoryPath(project: string, relative: string): string {
  const outside = () => new RangeError(`Path must stay within the repository: ${relative}`)
  if (leavesAtOnce(project) || leavesAtOnce(relative)) throw outside()
  const parts: string[] = []
  for (const part of [...segments(project), ...segments(relative)]) {
    if (part === '.') continue
    if (part === '..') {
      if (!parts.length) throw outside()
      parts.pop()
    } else parts.push(part)
  }
  return parts.join('/')
}

/**
 * Each declared scope's entries, normalized once per scope, by the scope itself: a request's scope is read for every
 * file it reads, and a request with another scope is another key.
 */
const scopeIndexes = new WeakMap<readonly string[], ReadonlySet<string>>()

/** `scope`'s entries, repository-relative, normalized. */
function scopeIndex(scope: readonly string[]): ReadonlySet<string> {
  const known = scopeIndexes.get(scope)
  if (known) return known
  const entries = new Set<string>()
  for (const entry of scope) {
    try {
      entries.add(repositoryPath('', entry))
    } catch {
      // An entry outside the repository holds nothing.
    }
  }
  scopeIndexes.set(scope, entries)
  return entries
}

/** Whether `normalized`, or a directory holding it, is one of `scope`'s entries (each repository-relative). */
export function inDeclaredScope(scope: readonly string[], normalized: string): boolean {
  const entries = scopeIndex(scope)
  const parts = normalized.split('/')
  return parts.some((_, index) => entries.has(parts.slice(0, index + 1).join('/')))
}

/**
 * Checks that `normalized` (repository-relative) names a file under `root` reached through directories alone: every
 * parent is a directory, none is a symlink, and the path itself exists and isn't one. `given` is the path as the
 * extractor gave it, which its errors name.
 */
export function beneath(root: string, normalized: string, given: string): void {
  if (!normalized) throw new Error(`Cannot access extractor input ${given}`)
  const parts = normalized.split('/')
  let cursor = root
  for (const [index, part] of parts.entries()) {
    cursor = join(cursor, part)
    let stat
    try {
      stat = lstatSync(cursor)
    } catch (error) {
      throw new Error(`Cannot access extractor input ${given}`, {cause: error})
    }
    if (stat.isSymbolicLink()) throw new Error(`Extractor input may not traverse symlinks: ${given}`)
    if (index + 1 < parts.length && !stat.isDirectory()) throw new Error(`Extractor input parent must be a directory: ${given}`)
  }
}

/**
 * The bytes of the regular file `normalized` (repository-relative) under `root`, at most `limit`. Once open, the path is
 * checked again, through directories alone, and must still name the very file opened, so a symlink swapped in while it
 * was opened is refused, never followed. A FIFO swapped in for the file is never waited on.
 */
export function readBeneath(root: string, normalized: string, given: string, limit: number): Uint8Array {
  const path = join(root, ...normalized.split('/'))
  let descriptor: number
  try {
    // Windows has no non-blocking open, nor FIFOs to swap in.
    descriptor = openSync(path, constants.O_RDONLY | (process.platform === 'win32' ? 0 : constants.O_NONBLOCK))
  } catch (error) {
    throw new Error(`Cannot open ${path}: ${error instanceof Error ? error.message : String(error)}`, {cause: error})
  }
  try {
    const opened = fstatSync(descriptor)
    if (!opened.isFile()) throw new Error(`Not a regular file: ${path}`)
    beneath(root, normalized, given)
    const named = lstatSync(path)
    if (named.ino !== opened.ino || named.dev !== opened.dev) throw new Error(`Extractor input may not traverse symlinks: ${given}`)
    if (opened.size > limit) throw new Error(`${path} exceeds ${limit} bytes`)
    // Read to the end, a byte past the bound at most: the file may grow while it is read.
    const bound = limit + 1
    const chunks: Buffer[] = []
    let length = 0
    while (length < bound) {
      const chunk = Buffer.alloc(Math.min(bound - length, Math.max(opened.size + 1 - length, READ_CHUNK_BYTES)))
      const read = readSync(descriptor, chunk, 0, chunk.length, null)
      if (read === 0) break
      chunks.push(chunk.subarray(0, read))
      length += read
    }
    if (length > limit) throw new Error(`${path} exceeded ${limit} bytes while reading`)
    return Buffer.concat(chunks, length)
  } finally {
    closeSync(descriptor)
  }
}
