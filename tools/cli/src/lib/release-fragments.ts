// A release leaves no changelog fragment behind (docs/maintainers/releasing.md#cutting-a-release). A change to the
// release version is a release, and its bump (`tools version <version>`) folds every fragment in changelog.d/ into
// CHANGELOG.md. A fragment still there merged after the bump ran: its change would ship in the release with its note
// left for the next one. CI runs this on the merge queue's commit too, so a late merge bounces the release pull request
// out of the queue instead.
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
