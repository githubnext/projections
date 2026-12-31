// Which installed packages a revision reads from the repository checkout rather than from its own `node_modules`.
import path from 'node:path'
import {lstat, realpath} from 'node:fs/promises'
import {containedIn, containedPath, type ExtractorContext} from '../shared.js'
import {absent} from './model.js'

/** Whether `file` is inside the directory `root`. */
function within(root: string, file: string): boolean {
  const relative = path.relative(root, path.resolve(file))
  return relative !== '..' && !relative.startsWith(`..${path.sep}`) && !path.isAbsolute(relative)
}

/**
 * Types of installed dependencies come from the checkout. A materialized revision has no ignored `node_modules`, so a
 * path under one that the revision lacks is read, read-only, from the same place in the repository checkout, following
 * links only within the checkout. So is one under an entry the runner lent the revision from the checkout
 * (`lentEntry`). A link into a workspace package (whose real path is outside every `node_modules`) maps back to that
 * package in the examined revision, so its source is the revision's, never the checkout's.
 */
export class InstalledPackages {
  private readonly context: ExtractorContext
  private readonly root: string
  private readonly checkout: string
  private readonly missing = new Map<string, boolean>()
  private readonly lent = new Map<string, boolean>()
  private listed: Set<string> | undefined

  constructor(context: ExtractorContext, root: string) {
    this.context = context
    this.root = root
    this.checkout = context.toolchain.checkout
  }

  /** Whether the installed package's file at `relative` (root-relative, through a `node_modules`) is the checkout's. */
  async fromCheckout(relative: string): Promise<boolean> {
    const segments = relative.split('/')
    const index = segments.indexOf('node_modules')
    if (index < 0 || this.checkout === this.root) return false
    const prefix = segments.slice(0, index + 1).join('/')
    // A workspace keeps ignored packages from earlier installs; only those the
    // revision itself lists are its own, the rest come from the checkout.
    if (this.context.input.repository.mode === 'workspace') {
      if (!this.listedModules().has(prefix)) return true
    } else if (await this.missingInRevision(prefix)) return true
    return this.lentEntry(segments, index)
  }

  private async missingInRevision(prefix: string): Promise<boolean> {
    const known = this.missing.get(prefix)
    if (known !== undefined) return known
    let missing = false
    try {
      await containedPath(this.context, prefix)
    } catch (error) {
      if (!absent(error)) throw error
      missing = true
    }
    this.missing.set(prefix, missing)
    return missing
  }

  /**
   * Whether the `node_modules` entry on the way to `segments` (`name` or `@scope/name` under the `node_modules` at
   * `index`) was lent to the revision from the checkout: the runner gives a copy the checkout's installed packages as
   * links in a `node_modules` of its own, each entry a link to the checkout's at the same path. Such an entry is read
   * as the checkout's, exactly as a revision without that `node_modules` reads it. Only a link that resolves to the
   * same real path as the checkout's own entry there counts, so reading through it reaches nothing the checkout's
   * entry doesn't; any other link that leaves the revision is still refused.
   */
  private async lentEntry(segments: string[], index: number): Promise<boolean> {
    const modules = segments.slice(0, index + 1)
    const [name, scoped] = segments.slice(index + 1)
    if (name === undefined) return false
    const candidates = [[...modules, name].join('/')]
    if (name.startsWith('@') && scoped !== undefined) candidates.push([...modules, name, scoped].join('/'))
    for (const entry of candidates) {
      let link: boolean
      try {
        link = (await lstat(path.join(this.root, entry))).isSymbolicLink()
      } catch (error) {
        if (!absent(error)) throw error
        return false
      }
      if (link) return this.resolvesToCheckout(entry)
    }
    return false
  }

  private async resolvesToCheckout(entry: string): Promise<boolean> {
    const known = this.lent.get(entry)
    if (known !== undefined) return known
    let same = false
    try {
      const revision = await realpath(path.join(this.root, entry))
      same = !within(this.root, revision) && revision === (await containedIn(this.checkout, entry))
    } catch (error) {
      if (!absent(error)) throw error
    }
    this.lent.set(entry, same)
    return same
  }

  /** The `node_modules` directories holding files the revision lists (committed packages). */
  private listedModules(): Set<string> {
    this.listed ??= new Set(
      this.context.files.flatMap(file => {
        const segments = file.split('/')
        const index = segments.indexOf('node_modules')
        return index < 0 ? [] : [segments.slice(0, index + 1).join('/')]
      }),
    )
    return this.listed
  }
}
