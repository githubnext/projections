// Reading the examined revision's files. Given an extractor request, the readers read through the SDK's, which reads
// only the revision's own files, never through a link, and also from Git objects; a caller with no request, such as a
// test over a fixture directory, reads regular files under the root.
import {lstatSync, readFileSync} from 'node:fs'
import path from 'node:path'
import type {Request} from '@githubnext/projections-sdk/extractor'

/** Reads `relative`, a file of the revision by its path in the project, as UTF-8 text of at most `maxBytes`. */
export type ReadRevision = (relative: string, maxBytes: number) => string

/** The SDK request's reader, as `ReadRevision`: its bytes, decoded as UTF-8, which a file must be. */
export function revisionReader(request: Request): ReadRevision {
  return (relative, maxBytes) => {
    const bytes = request.readBytes(relative, maxBytes)
    try {
      return new TextDecoder('utf-8', {fatal: true, ignoreBOM: true}).decode(bytes)
    } catch (error) {
      throw new Error(`${relative} isn't UTF-8 text`, {cause: error})
    }
  }
}

/** `relative`, read with `read` when the run gives one, else as a regular file under `root`, of at most `maxBytes`. */
export function revisionText(root: string, relative: string, maxBytes: number, read?: ReadRevision): string {
  if (read) return read(relative, maxBytes)
  const file = path.join(root, relative)
  const stat = lstatSync(file)
  if (!stat.isFile() || stat.size > maxBytes) {
    throw new Error(`${relative} must be a regular file of at most ${maxBytes} bytes`)
  }
  return readFileSync(file, 'utf8')
}

/** Whether a path, relative to the project, is the revision's: the SDK request's `exists`, which accepts `../`. */
export type RevisionHas = (relative: string) => boolean

/**
 * `relative` with its `.` segments and each `folder/..` pair resolved, as the SDK resolves a path in the project: a
 * leading `..` that remains leaves the project.
 */
export function resolvedPath(relative: string): string {
  const segments: string[] = []
  for (const segment of relative.replaceAll('\\', '/').split('/')) {
    if (segment === '' || segment === '.') continue
    else if (segment === '..' && segments.length > 0 && segments.at(-1) !== '..') segments.pop()
    else segments.push(segment)
  }
  return segments.join('/')
}

/** Whether `relative` is absolute, which no input may be. */
export const isAbsolutePath = (relative: string): boolean =>
  relative.startsWith('/') || relative.startsWith('\\') || /^[A-Za-z]:/u.test(relative)

/** Whether a resolved path leaves the project, which only the SDK's request may read. */
export const leavesProject = (resolved: string): boolean => resolved === '..' || resolved.startsWith('../')
