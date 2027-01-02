import path from 'node:path'
import type {Stats} from 'node:fs'
import {lstat, readdir, readFile} from 'node:fs/promises'
import {repositoryRoot, type ExtractorContext, type RevisionReader} from '../shared.js'
import {withoutBom} from '../json/parse.js'
import {absent, code, slash} from './model.js'
import {InstalledPackages} from './installed.js'
import {resolveInstalled} from './links.js'
import {MAX_INPUT_FILE_BYTES} from '../constants.js'

/** Whether a root-relative path goes through a `node_modules` folder: an installed package's, not the revision's own. */
const installedPath = (relative: string): boolean => relative.split('/').includes('node_modules')

/** A file the revision reader refuses: outside the declared scope, through a link, or one it can't read. */
export class RefusedInput extends Error {
  constructor(relative: string, cause: unknown) {
    super(`The revision reader refuses TypeScript input ${code(relative)}`, {cause})
  }
}

/** Where a file is read: an installed package's file on disk (`installed`), or one of the revision's through its reader. */
type Location = {readonly key: string; readonly installed: string} | {readonly key: string; readonly revision: string}

export function withinRoot(root: string, file: string): boolean {
  const relative = path.relative(root, path.resolve(file))
  return relative !== '..' && !relative.startsWith(`..${path.sep}`) && !path.isAbsolute(relative)
}

/**
 * The texts the compiler reads, loaded on demand from the examined revision.
 * The compiler asks for files and directories synchronously; what it asked for
 * and was not loaded yet is collected in `requested` and `requestedDirectories`
 * and loaded by `loadRequested` before the next resolution pass.
 *
 * Where a file is decides how it's read. Anywhere in the repository but a
 * `node_modules` folder, it's one of the revision's own files, read only through
 * the revision reader: one the revision lists or a declared build output, within
 * the declared scope, never through a link. Through a `node_modules` folder, it's
 * an installed package's, read from the revision or the checkout following links
 * only while they stay inside it; a link that lands back among the revision's own
 * files (a workspace package) is read through the reader again. A file the reader
 * refuses reads as absent, and fails a declared input.
 */
export class SourceFiles {
  readonly texts = new Map<string, string>()
  readonly missing = new Set<string>()
  /** Why the reader refused each file it refused, for a declared input that names one later. */
  private readonly refusals = new Map<string, RefusedInput>()
  readonly requested = new Set<string>()
  readonly requestedDirectories = new Set<string>()
  readonly directoryCache = new Map<string, string[]>()
  // Paths reached through an in-repository symlink (a workspace package under
  // `node_modules`), to their real file. The compiler reads both, but its
  // `realpath` maps an alias to the real file, so each file is one source; aliases
  // are never program roots, tsconfig matches or packages.
  readonly aliases = new Map<string, string>()
  /** Directories that are themselves links (a workspace package under `node_modules`), to their real directory. */
  readonly linkedDirectories = new Map<string, string>()
  private readonly checkout: string
  /** Which installed packages come from the checkout rather than the revision. */
  private readonly installed: InstalledPackages
  /** Each of the revision's folders, by its root-relative path, with the names of the folders in it, listed once. */
  private revisionFolders: Map<string, Set<string>> | undefined

  private readonly context: ExtractorContext
  readonly reader: RevisionReader
  readonly root: string

  constructor(context: ExtractorContext, root: string, reader: RevisionReader) {
    this.context = context
    this.root = root
    this.reader = reader
    this.checkout = context.toolchain.checkout
    this.installed = new InstalledPackages(context, root)
  }

  /** Where a root-relative path is read, and the path under the root it is known by (`key`). */
  async locate(relative: string): Promise<Location> {
    if (!installedPath(relative)) return this.inRevision(relative)
    if (await this.installed.fromCheckout(relative)) {
      const found = await resolveInstalled(this.checkout, relative)
      if ('installed' in found) return {key: path.join(this.root, ...found.offset.split('/')), installed: found.installed}
      return this.leftModules(relative, found)
    }
    this.ownerInRevision(relative)
    // The root as the request gives it, too: a link may name it so rather than by its real path.
    const found = await resolveInstalled(this.root, relative, [path.resolve(repositoryRoot(this.context))])
    if ('installed' in found) return {key: found.installed, installed: found.installed}
    return this.leftModules(relative, found)
  }

  /** Where an installed package's path that left `node_modules` leads: one of the revision's files, or a refused link. */
  private leftModules(relative: string, found: {readonly revision: string} | {readonly refused: string}): Location {
    if ('revision' in found) return this.inRevision(found.revision)
    else throw new RefusedInput(relative, new Error(`Extractor input may not traverse symlinks: ${found.refused}`))
  }

  /** `relative`, one of the revision's own files or folders, if its reader allows it; absent if the revision lacks it. */
  private inRevision(relative: string): Location {
    let exists: boolean
    try {
      exists = this.reader.exists(relative)
    } catch (error) {
      throw new RefusedInput(relative, error)
    }
    if (!exists) throw Object.assign(new Error(`Not one of the revision's files: ${relative}`), {code: 'ENOENT'})
    return {key: path.join(this.root, ...relative.split('/').filter(Boolean)), revision: relative}
  }

  /**
   * Refuses `relative` when the folder holding its first `node_modules` isn't one of the revision's folders, reached
   * without a link: links are followed only inside `node_modules`.
   */
  private ownerInRevision(relative: string): void {
    const segments = relative.split('/')
    const owner = segments.slice(0, segments.indexOf('node_modules')).join('/')
    if (!owner) return
    let folder: boolean
    try {
      folder = this.reader.isDir(owner)
    } catch (error) {
      throw new RefusedInput(relative, error)
    }
    if (!folder) throw new RefusedInput(relative, new Error(`${owner} is not one of the revision's folders`))
  }

  /** The text of `relative`, one of the revision's own files, through its reader. */
  /**
   * The text of `relative`, one of the revision's own files, through its reader, which reads at most 32 MiB. A larger
   * file is an error, as an installed package's is, never a file that reads as absent.
   */
  private async readRevision(relative: string): Promise<string> {
    try {
      return this.reader.readText(relative)
    } catch (error) {
      // Only to say why: the reader already found the path in the revision, with no link on its way.
      let stat: Stats | undefined
      try {
        stat = await lstat(path.join(this.root, ...relative.split('/')))
      } catch (statError) {
        if (!absent(statError)) throw statError
      }
      if (stat?.isFile() === true && stat.size > MAX_INPUT_FILE_BYTES) {
        throw new Error(`Input must be a regular file under 32 MiB: ${code(relative)}`, {cause: error})
      }
      throw new RefusedInput(relative, error)
    }
  }

  /** The names of the folders in the revision's folder `relative`, from the files its reader lists. */
  private revisionChildren(relative: string): string[] {
    if (!this.revisionFolders) {
      this.revisionFolders = new Map()
      for (const file of this.reader.files()) {
        const parts = file.split('/')
        for (let index = 0; index + 1 < parts.length; index++) {
          const parent = parts.slice(0, index).join('/')
          const children = this.revisionFolders.get(parent) ?? new Set()
          children.add(parts[index] ?? '')
          this.revisionFolders.set(parent, children)
        }
      }
    }
    return [...(this.revisionFolders.get(relative) ?? [])].toSorted()
  }

  within = (file: string): boolean => withinRoot(this.root, file)

  private missingInput(file: string, cause?: unknown): Error {
    const name = code(slash(path.relative(this.root, file)))
    if (cause instanceof RefusedInput) {
      // The reader's own reason: outside the declared scope, through a link, or not one of the revision's files.
      const reason = cause.cause instanceof Error ? `: ${cause.cause.message}` : ''
      return new Error(`Cannot read TypeScript input ${name}${reason}`, {cause})
    }
    return new Error(`Missing TypeScript input: ${name}`, cause === undefined ? undefined : {cause})
  }

  async load(name: string, required = false): Promise<boolean> {
    const file = path.resolve(name)
    if (this.texts.has(file) || this.missing.has(file)) {
      if (required && this.missing.has(file)) throw this.missingInput(file, this.refusals.get(file))
      return false
    }
    if (!this.within(file)) {
      if (required) throw new Error(`TypeScript inputs must stay within the repository: ${code(file)}`)
      return false
    }
    try {
      return await this.read(file)
    } catch (error) {
      if (!absent(error) && !(error instanceof RefusedInput)) throw error
      this.missing.add(file)
      if (error instanceof RefusedInput) this.refusals.set(file, error)
      if (!required) return false
      // An input the revision lacks is missing, said in these words alone; one the reader refuses says why.
      throw this.missingInput(file, error instanceof RefusedInput ? error : undefined)
    }
  }

  private async read(file: string): Promise<boolean> {
    const relative = slash(path.relative(this.root, file))
    const location = await this.locate(relative)
    const {key} = location
    let text = this.texts.get(key)
    if ('revision' in location) {
      if (this.reader.isDir(location.revision)) {
        this.missing.add(file)
        return false
      }
      // The compiler's own `sys.readFile` drops a byte order mark too, so manifests and sources read as `tsc` reads them.
      text ??= withoutBom(await this.readRevision(location.revision))
    } else {
      const stat = await lstat(location.installed)
      if (!stat.isFile()) {
        this.missing.add(file)
        return false
      }
      if (stat.size > MAX_INPUT_FILE_BYTES) throw new Error(`Input must be a regular file under 32 MiB: ${code(relative)}`)
      text ??= withoutBom(await readFile(location.installed, 'utf8'))
    }
    this.texts.set(file, text)
    if (key !== file) {
      this.aliases.set(file, key)
      this.texts.set(key, text)
      await this.linkDirectory(path.dirname(file))
    }
    return true
  }

  /** Records where `directory` really is, when it resolves elsewhere: a linked file alone doesn't link its directory. */
  private async linkDirectory(directory: string): Promise<void> {
    if (this.linkedDirectories.has(directory) || !this.within(directory) || directory === this.root) return
    try {
      const {key} = await this.locate(slash(path.relative(this.root, directory)))
      this.linkedDirectories.set(directory, key)
    } catch (error) {
      if (!absent(error) && !(error instanceof RefusedInput)) throw error
    }
  }

  /** Loads what the compiler asked for since the last call; reports whether anything new appeared. */
  async loadRequested(): Promise<boolean> {
    let changed = false
    for (const file of this.requested) changed = (await this.load(file)) || changed
    for (const directory of this.requestedDirectories) changed = (await this.loadDirectory(directory)) || changed
    this.clearRequests()
    return changed
  }

  private async loadDirectory(directory: string): Promise<boolean> {
    try {
      const location = await this.locate(slash(path.relative(this.root, directory)))
      const children =
        'revision' in location
          ? this.revisionChildren(location.revision)
          : (await readdir(location.installed, {withFileTypes: true}))
              .filter(child => child.isDirectory() || child.isSymbolicLink())
              .map(child => child.name)
              .toSorted()
      this.directoryCache.set(directory, children)
      return children.length > 0
    } catch (error) {
      if (!absent(error) && !(error instanceof RefusedInput)) throw error
      this.directoryCache.set(directory, [])
      return false
    }
  }

  clearRequests(): void {
    this.requested.clear()
    this.requestedDirectories.clear()
  }
}
