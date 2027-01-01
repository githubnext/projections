// The `release-commit` gate: a release's version commit is exactly what `tools version <version>` writes at its parent,
// the cut (release-bump.ts): every manifest, lockfile, agent prompt and reference page as the bump sets them, and
// nothing else beyond CHANGELOG.md and the fragments it folded. ci-release.ts lets such a commit run the release set
// instead of everything; this checks the exact files, with the packages the planner can't load installed.
import {mkdtempSync, readFileSync, rmSync} from 'node:fs'
import {tmpdir} from 'node:os'
import {join} from 'node:path'
import {notVersionBump, workspaceVersion} from './ci-release.ts'
import {isFragmentPath} from './fragment-path.ts'
import type {Plan} from './gates.ts'
import type {Problem} from './problems.ts'
import {setReleaseVersion} from './release-bump.ts'
import {git} from './repo.ts'

/** Files the bump's fold writes, whose content the maintainer may edit (CHANGELOG.md), or deletes (fragments). */
const folded = (path: string) => path === 'CHANGELOG.md' || isFragmentPath(path)

/**
 * The files where HEAD differs from what the bump writes at `base`: a file the commit changes that the bump doesn't,
 * or one either changes that the other leaves different.
 */
export function releaseCommitProblems(root: string, base: string, version: string): Problem[] {
  const scratch = mkdtempSync(join(tmpdir(), 'release-commit-'))
  const checkout = join(scratch, 'cut')
  try {
    if (git(root, ['worktree', 'add', '--quiet', '--detach', checkout, base]) === undefined) {
      return [{file: 'Cargo.toml', line: undefined, message: `Couldn't check ${base} out beside this checkout to bump it again`}]
    }
    const bumped = new Set(setReleaseVersion(checkout, version))
    const committed = (git(root, ['diff', '--name-only', '--no-renames', base, 'HEAD']) ?? '').split('\n').filter(Boolean)
    const paths = [...new Set([...bumped, ...committed])].filter(path => !folded(path)).toSorted()
    return paths.flatMap(path => {
      const ours = git(root, ['show', `HEAD:${path}`])
      let theirs: string | undefined
      try {
        theirs = readFileSync(join(checkout, path), 'utf8')
      } catch {
        theirs = undefined
      }
      if (ours !== undefined && ours === theirs?.trimEnd()) return []
      return [{file: path, line: undefined, message: `The version commit's ${path} isn't what tools version ${version} writes at ${base}`}]
    })
  } finally {
    git(root, ['worktree', 'remove', '--force', checkout])
    rmSync(scratch, {recursive: true, force: true})
  }
}

/** The gate's plan: only for a commit whose change from `base` looks like the bump alone, with one parent. */
export function releaseCommitPlan(root: string, base: string | undefined): Plan {
  if (!base) return {skip: 'no base commit to compare with'}
  if (git(root, ['rev-parse', '--verify', '--quiet', 'HEAD^2']) !== undefined) return {skip: 'a merge, not a version commit'}
  const notBump = notVersionBump(root, base)
  if (notBump !== undefined) return {skip: `not a release's version commit: ${notBump}`}
  const version = workspaceVersion(git(root, ['show', 'HEAD:./Cargo.toml']) ?? '') ?? ''
  return {internal: () => releaseCommitProblems(root, base, version)}
}
