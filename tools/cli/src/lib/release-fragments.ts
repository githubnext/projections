// A release leaves no changelog fragment behind (docs/maintainers/releasing.md#cutting-a-release). A change to the
// release version is a release, and its bump (`tools version <version>`) folds every fragment in changelog.d/ into
// CHANGELOG.md. A fragment still there merged after the bump ran: its change would ship in the release with its note
// left for the next one. A release branch cut from an earlier commit (`tools version --at`) merges back with a merge
// commit, so fragments that merged to main after the cut stay behind for the next release: there, only a fragment at a
// path the release branch folded is left over.
import {fragmentDirectory} from './changelog.ts'
import {cargoVersion} from './release.ts'
import {git, readText} from './repo.ts'

export interface VersionChange {
  /** The release version at the base. */
  from: string
  /** The release version in the working tree. */
  to: string
}

/** The release version at the base commit and in the working tree when they differ; undefined when either is unknown. */
export function releaseSince(root: string, base: string): VersionChange | undefined {
  // `./` reads the file relative to `root`, which may be a nested repository's subdirectory rather than its top.
  const from = cargoVersion(git(root, ['show', `${base}:./Cargo.toml`]) ?? '')
  const to = cargoVersion(readText(root, 'Cargo.toml') ?? '')
  return from && to && from !== to ? {from, to} : undefined
}

/**
 * When the checkout is a merge (a pull request's merge commit, or a release branch merged back into main), the
 * fragments its second parent's side folded since the two sides last met: what the release branch's version commit
 * deleted from changelog.d/. Undefined for a commit with one parent, or when Git can't tell, so the gate stays strict.
 */
export function foldedOnMergedSide(root: string): Set<string> | undefined {
  const merged = git(root, ['rev-parse', '--verify', '--quiet', 'HEAD^2'])
  const base = merged === undefined ? undefined : git(root, ['merge-base', 'HEAD^1', 'HEAD^2'])
  if (merged === undefined || !base) return undefined
  const deleted = git(root, ['diff', '--name-only', '--no-renames', '--diff-filter=D', base, merged, '--', `${fragmentDirectory}/`])
  if (deleted === undefined) return undefined
  // Paths relative to the repository's top; changelog.d/ sits there, as in fragmentFiles.
  return new Set(deleted.split('\n').filter(line => line.startsWith(`${fragmentDirectory}/`)))
}
