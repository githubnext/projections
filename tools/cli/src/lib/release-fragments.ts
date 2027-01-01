// A release leaves no changelog fragment behind (docs/maintainers/releasing.md#cutting-a-release). A change to the
// release version is a release, and its bump (`tools version <version>`) folds every fragment in changelog.d/ into
// CHANGELOG.md. A fragment still there merged after the bump ran: its change would ship in the release with its note
// left for the next one. A release branch cut from an earlier commit (`tools version --at`) merges back with a merge
// commit, so fragments that merged to main after the cut stay behind for the next release: there, only a fragment at a
// path the release branch folded is left over.
import {fragmentDirectory} from './changelog.ts'
import {isFragmentPath} from './fragment-path.ts'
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

/** The release version at a commit, read from its root `Cargo.toml`. */
const versionAt = (root: string, commit: string): string | undefined => cargoVersion(git(root, ['show', `${commit}:./Cargo.toml`]) ?? '')

/**
 * Whether the checkout is a merge whose second parent's side it can't read back to where the sides met: a shallow
 * clone, such as CI's two-commit checkouts. Only the `release-fragments` job deepens its own to read it.
 */
export function mergedSideOutOfReach(root: string): boolean {
  if (git(root, ['rev-parse', '--verify', '--quiet', 'HEAD^2']) === undefined) return false
  if (git(root, ['rev-parse', '--is-shallow-repository']) !== 'true') return false
  const oldest = git(root, ['rev-list', '--first-parent', 'HEAD^2', '^HEAD^1'])?.split('\n').findLast(Boolean)
  const met = git(root, ['merge-base', 'HEAD^1', 'HEAD^2']) !== undefined
  return !met || (oldest !== undefined && git(root, ['rev-parse', '--verify', '--quiet', `${oldest}^1`]) === undefined)
}

/**
 * When the checkout is a merge (a pull request's merge commit, or a release branch merged back into main), the
 * fragments the release side's version commit folded: what it deleted from changelog.d/, and any it left. The version commit is the
 * oldest commit on that side's first-parent chain, since the sides met, that changes the release version. Read from
 * that commit itself, so a later merge of main into the release branch that brings a folded fragment back doesn't
 * hide it. Empty when the version commit folded nothing (a release with no fragments still merges back); undefined
 * for a commit with one parent, when neither side has a version commit, or when Git can't tell, so the gate stays
 * strict.
 */
export function foldedOnMergedSide(root: string): Set<string> | undefined {
  if (git(root, ['rev-parse', '--verify', '--quiet', 'HEAD^2']) === undefined) return undefined
  // A pull request's merge, or a release branch merged back, has the release on its second parent; main merged into a
  // release branch to resolve a conflict has it on its first. The side whose own commits change the version is it.
  const sides = [foldedOnSide(root, 'HEAD^2', 'HEAD^1'), foldedOnSide(root, 'HEAD^1', 'HEAD^2')]
  if (sides.includes(undefined)) return undefined
  return sides.find(folded => folded && folded.size > 0) ?? sides.find(folded => folded !== null) ?? undefined
}

/**
 * The fragments the version commit on `side`'s first-parent chain, since it met `other`, folded or should have: what
 * it deleted, and any it still holds, since the bump folds every fragment at the cut. The version commit is the oldest
 * commit there that changes the release version. Null when that chain changes no version; undefined when Git can't
 * tell.
 */
function foldedOnSide(root: string, side: string, other: string): Set<string> | null | undefined {
  const chain = git(root, ['rev-list', '--first-parent', side, `^${other}`])
  if (chain === undefined) return undefined
  const version = chain
    .split('\n')
    .filter(Boolean)
    .toReversed()
    .find(commit => {
      const now = versionAt(root, commit)
      return now !== undefined && now !== versionAt(root, `${commit}^1`)
    })
  if (version === undefined) return null
  const deleted = git(root, [
    'diff',
    '--name-only',
    '--no-renames',
    '--diff-filter=D',
    `${version}^1`,
    version,
    '--',
    `${fragmentDirectory}/`,
  ])
  const kept = git(root, ['ls-tree', '--name-only', version, `${fragmentDirectory}/`])
  if (deleted === undefined || kept === undefined) return undefined
  // Paths relative to the repository's top; changelog.d/ sits there, as in fragmentFiles.
  return new Set([...deleted.split('\n'), ...kept.split('\n')].filter(isFragmentPath))
}
