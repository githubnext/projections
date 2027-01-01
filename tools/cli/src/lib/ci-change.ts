// The change a CI plan (ci-plan.ts) is made for: the files changed since the merge base with a ref, as `tools affected`
// lists them (committed, staged, unstaged and untracked), and their contents before and after, which lockfiles compare.
// CI's `changes` job and `tools ci explain` both read the change through this.
import {readFileSync} from 'node:fs'
import {join} from 'node:path'
import type {Contents} from './ci-files.ts'
import {changedFiles} from './git.ts'
import {git} from './repo.ts'

export interface ChangeSince {
  base: string
  commit: string
  paths: string[]
  contents: Contents
}

/** A file's contents at `commit` (before) and in the working tree (after). */
export function contentsSince(root: string, commit: string): Contents {
  return {
    diff: path => git(root, ['diff', '-U0', '--no-color', commit, '--', path]),
    before: path => git(root, ['show', `${commit}:${path}`]),
    after: path => {
      try {
        return readFileSync(join(root, path), 'utf8')
      } catch {
        return undefined
      }
    },
  }
}

export function changeSince(root: string, base: string): ChangeSince {
  const commit = git(root, ['merge-base', 'HEAD', base])
  if (commit === undefined) throw new Error(`No merge base with ${base}; fetch it, or pass --base`)
  const paths = changedFiles(root, {ref: base, commit, reason: '--base'}).map(change => change.path)
  return {base, commit, paths, contents: contentsSince(root, commit)}
}

/** A Git object ID: 40 hexadecimal digits (SHA-1) or 64 (SHA-256). */
const objectId = /^(?:[0-9a-f]{40}|[0-9a-f]{64})$/u

/** The prefix of a release branch's ref, `release/<version>` from `tools version --at`. */
const releaseBranch = 'refs/heads/release/'

/**
 * What a push is compared with (decision 0051): the commit the branch was at before it (`github.event.before`), however
 * many commits the push holds, or, when there's none to compare with (a new branch's all-zero ID, a force-push, a
 * commit Git doesn't have), a reason to run everything. A push to a release branch is compared with its commit's
 * parent when that parent, the cut, is on main (`cutOnMain`): the version commit's own change, which runs the release
 * set when it's the bump alone (ci-release.ts) and everything otherwise (docs/maintainers/releasing.md). Any other
 * push to a release branch (commits on top of the cut besides the bump, or a fix after it) runs everything.
 */
export function pushBase(
  before: string,
  forced: boolean,
  known: (commit: string) => boolean,
  ref = '',
  cutOnMain: () => boolean = () => false,
): {since: string} | {full: string} | {release: string} {
  if (ref.startsWith(releaseBranch) && cutOnMain()) return {release: 'HEAD^1'}
  if (ref.startsWith(releaseBranch)) return {full: "a push to a release branch whose commit's parent isn't on main"}
  if (forced) return {full: 'a force-push: no earlier commit of the branch to compare it with'}
  if (!objectId.test(before) || /^0+$/u.test(before)) return {full: 'a push with no earlier commit to compare it with (a new branch)'}
  if (!known(before)) return {full: `a push whose earlier commit ${before} couldn't be fetched`}
  return {since: before}
}

/** The files committed between `commit` and HEAD, compared directly (no merge base), and their contents before and after. */
export function changeBetween(root: string, commit: string): ChangeSince {
  const paths = (changedFiles(root, {ref: commit, commit, reason: '--before'}, 'HEAD') ?? []).map(change => change.path)
  return {base: commit, commit, paths, contents: contentsSince(root, commit)}
}
