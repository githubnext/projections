// Where the publish command (publish.mjs) commits snapshots, and the checks it makes of them first. No dependencies.
import {projectionId} from './artifact.mjs'
import {commitSha, maxSnapshots, sha256, snapshotName, snapshotThemes} from './lib.mjs'

/** The bytes every PNG starts with. */
const pngSignature = Buffer.from('\x89PNG\r\n\x1a\n', 'latin1')

/** A directory in the repository for committed snapshots, such as `.github/projections/snapshots`. */
export function repositoryDirectory(text, input = 'path') {
  const value = String(text ?? '')
    .trim()
    .replaceAll(/^\/+|\/+$/gu, '')
  const parts = value.split('/')
  if (!value || value.length > 200 || parts.some(part => !/^[\w.-]+$/u.test(part) || part === '.' || part === '..' || part === '.git')) {
    throw new Error(`${input} must be a relative directory such as .github/projections/snapshots, not ${JSON.stringify(text)}`)
  }
  return value
}

export const branchName = /^(?!-|\/|.*(?:\.\.|\/\/|\.lock$|\/$|@\{))[\w./-]{1,100}$/u
/** Where publish commits snapshots on the default branch, unless `path` says otherwise. */
export const defaultSnapshotsPath = '.github/projections/snapshots'
/** The commit message of snapshots publish commits for a push, unless `message` says otherwise. */
export const defaultSnapshotsMessage = 'Update Projections snapshots'

/**
 * Where the publish command commits a run's snapshots, if anywhere (`{reason}` says why not), from their subject:
 *
 * - A push to the default branch: into `path`, on the default branch while it is still at the projected commit, or,
 *   with `branch`, on that dedicated branch.
 * - A pull request: under `pull/<number>/` on the dedicated `branch` (needed), so a comment can show them; not from a
 *   fork's `pull_request` run, whose token is read-only.
 *
 * A dedicated branch is created without history when missing, and is never the default branch or the pull request's
 * base or head. `names` are the inputs to name in errors.
 */
export function publishTarget(subject, event, {branch, path, message}, repository, names = {branch: 'branch', path: 'path'}) {
  const defaultBranch = event?.repository?.default_branch
  const pull = event?.pull_request
  if (branch) {
    if (!branchName.test(branch)) throw new Error(`${names.branch} ${JSON.stringify(branch)} is not a valid branch name`)
    if ([defaultBranch, pull?.base?.ref, pull?.head?.ref].includes(branch)) {
      throw new Error(`${names.branch} must be a dedicated branch, not the pull request base, head or default branch`)
    }
  }
  if (subject.kind === 'push') {
    if (typeof defaultBranch !== 'string' || subject.ref !== `refs/heads/${defaultBranch}`) {
      return {reason: `snapshots are committed only for pushes to the default branch${defaultBranch ? ` (${defaultBranch})` : ''}`}
    }
    const directory = repositoryDirectory(path || defaultSnapshotsPath, names.path)
    const text = message || defaultSnapshotsMessage
    if (!branch) return {branch: defaultBranch, directory, expected: subject.revision, message: text}
    return {branch, directory, orphan: true, message: text}
  }
  if (!branch) return {reason: `a pull request's snapshots are committed only to a dedicated branch, and ${names.branch} is not set`}
  // A fork's pull_request run gets a read-only token. Other events, such as a workflow_run, run with the base repository's.
  if (pull && pull.head?.repo?.full_name !== repository) return {reason: 'pull requests from forks get a read-only token'}
  return {branch, directory: `pull/${subject.number}`, orphan: true, message: `Projections snapshots for #${subject.number}`}
}

/**
 * The publish command's options from the Projections Action's deprecated snapshots-commit, snapshots-path,
 * snapshots-commit-message and snapshots-branch inputs, which kept the behaviour they had: snapshots-commit for pushes
 * to the default branch, snapshots-branch for pull requests. `{reason}` when neither applies.
 */
export function deprecatedPublishOptions(subject, {commit, path, branch, message}) {
  if (subject.kind === 'push') return commit ? {branch: '', path, message} : {reason: 'snapshots-commit is not true'}
  return branch ? {branch, path, message} : {reason: 'snapshots-branch is not set'}
}

/** The inputs that name the publish command's options in deprecatedPublishOptions' errors. */
export const deprecatedPublishNames = {branch: 'snapshots-branch', path: 'snapshots-path'}

/**
 * Checks a snapshots index before its images are committed, throwing on anything unexpected: each image is
 * `<id>.<theme>.png` for a valid projection ID and theme, is a PNG and has the SHA-256 the index lists. `read` reads
 * one of its files.
 */
export function checkSnapshots(index, read) {
  const fail = why => {
    throw new Error(`The snapshots can't be published: ${why}`)
  }
  if (index?.format !== 'projections.snapshots' || index.version !== 0) fail('the index is not a projections.snapshots index')
  if (!['push', 'pull-request'].includes(index.subject?.kind) || !commitSha.test(index.subject.revision ?? '')) {
    fail('the index names no commit')
  }
  if (index.subject.kind === 'pull-request' && (!Number.isSafeInteger(index.subject.number) || index.subject.number < 1)) {
    fail('the index names no pull request')
  }
  if (!Array.isArray(index.snapshots) || index.snapshots.length > maxSnapshots * snapshotThemes.length) fail('the index lists no snapshots')
  return index.snapshots.map(snapshot => {
    if (!projectionId.test(snapshot?.id ?? '') || !snapshotThemes.includes(snapshot.theme)) fail(`${snapshot?.path} is not a snapshot`)
    if (snapshot.path !== snapshotName(snapshot.id, snapshot.theme)) {
      fail(`${snapshot.path} is not ${snapshot.id}'s ${snapshot.theme} snapshot`)
    }
    const bytes = read(snapshot.path)
    if (!bytes.subarray(0, pngSignature.length).equals(pngSignature) || sha256(bytes) !== snapshot.sha256) {
      fail(`${snapshot.path} isn't the PNG the index lists`)
    }
    return {name: snapshot.path, bytes}
  })
}
