// How a path through a `node_modules` folder resolves: one name at a time, as the file system would, following a link
// only inside `node_modules` and never out of the repository (or the checkout).
import path from 'node:path'
import {lstat, readlink} from 'node:fs/promises'
import {MAX_INSTALLED_LINKS} from '../constants.ts'

/**
 * Where an installed package's path leads: a file or folder of an installed package (`installed`, its path, and
 * `offset`, that path relative to the directory it was found under), one of the revision's own files it leads back to
 * (`revision`, relative to the project, for the revision's reader to read), or a link outside `node_modules`, which is
 * never followed (`refused`).
 */
export type Resolved = {readonly installed: string; readonly offset: string} | {readonly revision: string} | {readonly refused: string}

/** The separators of a path's names: `\\` as well as `/` on Windows, and only `/` elsewhere, where `\\` is a character. */
const SEPARATORS = process.platform === 'win32' ? /[\\/]/u : /\//u

/** The names of `file`, split on the platform's separators, as written: `.`, `..` and empty names kept for the walk. */
const namesOf = (file: string): string[] => file.split(SEPARATORS)

/** A Windows link target's long-path prefix, which names the same path. */
const LONG_PATH = '\\\\?\\'

/**
 * The names an absolute link target has below one of `bases` (the same directory, spelled each way), as written, `..`
 * included; none when it isn't written below any of them.
 */
function belowBase(bases: readonly string[], target: string): string[] | undefined {
  const names = namesOf(target.startsWith(LONG_PATH) ? target.slice(LONG_PATH.length) : target).filter(name => name !== '')
  for (const base of bases) {
    const prefix = namesOf(path.resolve(base)).filter(name => name !== '')
    if (prefix.length <= names.length && prefix.every((name, index) => sameName(name, names[index] ?? ''))) {
      return names.slice(prefix.length)
    }
  }
  return undefined
}

/** Whether two names of a folder are the same one: on Windows, whose file names ignore case, whatever their case. */
function sameName(one: string, other: string): boolean {
  if (process.platform === 'win32') return one.toUpperCase() === other.toUpperCase()
  else return one === other
}

/** The error for a link that leaves `base`. */
const leaves = (relative: string): Error => new Error(`Extractor input may not traverse symlinks that leave the repository: ${relative}`)

/**
 * Resolves `relative`, a path under `base` through a `node_modules` folder, one name at a time, as the file system
 * would, from folders already resolved: a link is followed only where it sits inside a `node_modules` folder (or is
 * one), by its target as written (a `..` in it is taken after the links before it), and only while that stays under
 * `base` (whose other spellings `spellings` gives). Every link of a chain is checked so. A link outside every
 * `node_modules` folder is never followed (`refused`). Once a link leads out of them, the rest of the path, as written,
 * is one of the revision's own files (`revision`), for the revision's reader to read as the revision lays it out. A link
 * that leaves `base` is an error.
 */
export async function resolveInstalled(base: string, relative: string, spellings: readonly string[] = []): Promise<Resolved> {
  const pending = namesOf(relative)
  // The folders resolved so far, from `base`: none of them a link.
  let done: string[] = []
  for (let hops = 0; pending.length > 0;) {
    const part = pending.shift() ?? ''
    if (part === '' || part === '.') continue
    if (part === '..') {
      if (done.length === 0) throw leaves(relative)
      done.pop()
      continue
    }
    // A link led out of every `node_modules` folder: the rest is the revision's own, which its reader reads as it lays
    // it out (never the checkout's), refusing a link on it, so it isn't walked here.
    if (hops > 0 && part !== 'node_modules' && !done.includes('node_modules')) {
      return {revision: [...done, part, ...pending].join('/')}
    }
    done.push(part)
    const found = await lstat(path.join(base, ...done))
    if (!found.isSymbolicLink()) {
      // A name after a file, even `..`, is no path, as the file system says.
      if (pending.length > 0 && !found.isDirectory()) {
        throw Object.assign(new Error(`Not a directory: ${done.join('/')}`), {code: 'ENOTDIR'})
      }
      continue
    }
    if (!done.includes('node_modules')) return {refused: done.join('/')}
    if (++hops > MAX_INSTALLED_LINKS) throw new Error(`Too many links on the way to installed package file ${relative}`)
    const target = await readlink(path.join(base, ...done))
    done.pop()
    if (path.isAbsolute(target) || target.startsWith(LONG_PATH)) {
      const below = belowBase([base, ...spellings], target)
      if (below === undefined) throw leaves(relative)
      done = []
      pending.unshift(...below)
    } else pending.unshift(...namesOf(target))
  }
  if (done.includes('node_modules')) return {installed: path.join(base, ...done), offset: done.join('/')}
  else return {revision: done.join('/')}
}
