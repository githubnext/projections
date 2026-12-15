// Where the publish command (publish.mjs) commits snapshots, and the checks it makes of them first. No dependencies.
import {projectionId} from './artifact.mjs'
import {animationName, commitSha, maxSnapshots, sha256, snapshotName, snapshotThemes} from './lib.mjs'

/** The bytes every PNG starts with. */
const pngSignature = Buffer.from('\x89PNG\r\n\x1a\n', 'latin1')
/** The most bytes of one image publish commits: a snapshot is a few hundred KiB, a large drawing a few MiB. */
export const maxImageBytes = 10 * 1024 * 1024
/** The most bytes of all the images publish commits at once: every image at its largest would be too many. */
export const maxImagesBytes = 100 * 1024 * 1024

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

/** The branches an event names: the default branch, and a pull request's base and head, a workflow run's included. */
function eventBranches(event) {
  const pulls = [event?.pull_request, ...(event?.workflow_run?.pull_requests ?? [])]
  return [
    event?.repository?.default_branch,
    event?.workflow_run?.head_branch,
    ...pulls.flatMap(pull => [pull?.base?.ref, pull?.head?.ref]),
  ].filter(Boolean)
}

/**
 * Why snapshots can't be the ones this workflow run's event made, or undefined when they can: a push's must be of
 * the pushed commit and ref; a pull request's of that pull request and head; a workflow_run's of a pull request whose
 * head the run ran for. Any other event publishes nothing. The snapshots may come from an artifact, so their subject
 * is checked against the event before it decides where they go.
 */
export function subjectProblem(subject, eventName, event) {
  if (eventName === 'push') {
    if (subject?.kind !== 'push' || subject.revision !== event?.after || subject.ref !== event?.ref) {
      return `they aren't of the pushed commit ${String(event?.after).slice(0, 7)} on ${event?.ref}`
    }
    return undefined
  }
  const pull = event?.pull_request
  if (eventName === 'pull_request') {
    if (subject?.kind !== 'pull-request' || subject.number !== pull?.number || subject.head !== pull?.head?.sha) {
      return `they aren't of pull request #${pull?.number}'s head ${String(pull?.head?.sha).slice(0, 7)}`
    }
    return undefined
  }
  if (eventName === 'workflow_run') {
    if (subject?.kind !== 'pull-request' || subject.head !== event?.workflow_run?.head_sha) {
      return `they aren't of a pull request at the head ${String(event?.workflow_run?.head_sha).slice(0, 7)} the triggering run ran for`
    }
    return undefined
  }
  return `publish runs on push, pull_request and workflow_run events, not ${eventName}`
}

/**
 * Where a pull request's images go on the dedicated branch, by what they show (the snapshots index's `of`): a run's
 * snapshots of its merge commit, or the compare command's images of what the pull request changes.
 */
const pullRequestImages = {
  run: number => ({directory: `pull/${number}`, message: `Projections snapshots for #${number}`}),
  comparison: number => ({directory: `pull/${number}/compare`, message: `Projections comparison for #${number}`}),
}

/**
 * Where the publish command commits a run's snapshots, if anywhere (`{reason}` says why not), from their subject:
 *
 * - A push to the default branch: into `path`, on the default branch while it is still at the projected commit, or,
 *   with `branch`, on that dedicated branch.
 * - A pull request: under `pull/<number>/` (the compare command's images under `pull/<number>/compare/`, `of`
 *   `comparison`) on the dedicated `branch` (needed), so a comment can show them; not from a
 *   fork's `pull_request` run, whose token is read-only.
 *
 * A dedicated branch is created without history when missing, and is never the default branch or the pull request's
 * base or head. `names` are the inputs to name in errors.
 */
export function publishTarget(subject, event, {branch, path, message, of = 'run'}, repository, names = {branch: 'branch', path: 'path'}) {
  const defaultBranch = event?.repository?.default_branch
  const pull = event?.pull_request
  if (branch) {
    if (!branchName.test(branch)) throw new Error(`${names.branch} ${JSON.stringify(branch)} is not a valid branch name`)
    if (eventBranches(event).includes(branch)) {
      throw new Error(`${names.branch} must be a dedicated branch, not the pull request base, head or default branch`)
    }
  }
  // A fork's pull_request run gets a read-only token, whatever the snapshots claim to be.
  if (pull && pull.head?.repo?.full_name !== repository) return {reason: 'pull requests from forks get a read-only token'}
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
  const {directory, message: text} = pullRequestImages[of](subject.number)
  return {branch, directory, orphan: true, message: text}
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
 * `<id>.<theme>.png` for a valid projection ID and theme (or, in a comparison's, `animated` and
 * `<id>.<theme>.animated.png`, the compare command's apng), is a PNG and has the SHA-256 the index lists, and its size
 * (and theirs together) is within bounds. `size` says how big one of its files is, before `read` reads it, so an
 * artifact can't make publish read more than it commits.
 */
export function checkSnapshots(index, read, size) {
  const fail = why => {
    throw new Error(`The snapshots can't be published: ${why}`)
  }
  if (index?.format !== 'projections.snapshots' || index.version !== 0) fail('the index is not a projections.snapshots index')
  if (!Object.hasOwn(pullRequestImages, index.of ?? 'run')) fail(`the index shows ${index.of}, not a run or a comparison`)
  if (!['push', 'pull-request'].includes(index.subject?.kind) || !commitSha.test(index.subject.revision ?? '')) {
    fail('the index names no commit')
  }
  if (index.subject.kind === 'pull-request' && (!Number.isSafeInteger(index.subject.number) || index.subject.number < 1)) {
    fail('the index names no pull request')
  }
  // A comparison's may list each projection's animated images beside its stills.
  const comparison = index.of === 'comparison'
  const kinds = comparison ? 2 : 1
  if (!Array.isArray(index.snapshots) || index.snapshots.length > maxSnapshots * snapshotThemes.length * kinds) {
    fail('the index lists no snapshots')
  }
  let total = 0
  return index.snapshots.map(snapshot => {
    if (!projectionId.test(snapshot?.id ?? '') || !snapshotThemes.includes(snapshot.theme)) fail(`${snapshot?.path} is not a snapshot`)
    if (snapshot.animated !== undefined && !(comparison && snapshot.animated === true)) {
      fail(`${snapshot.path} is not a comparison's animation`)
    }
    const name = snapshot.animated ? animationName : snapshotName
    if (snapshot.path !== name(snapshot.id, snapshot.theme)) {
      fail(`${snapshot.path} is not ${snapshot.id}'s ${snapshot.theme} ${snapshot.animated ? 'animation' : 'snapshot'}`)
    }
    total += size(snapshot.path)
    if (size(snapshot.path) > maxImageBytes) fail(`${snapshot.path} is over ${maxImageBytes} bytes`)
    if (total > maxImagesBytes) fail(`the snapshots are over ${maxImagesBytes} bytes together`)
    const bytes = read(snapshot.path)
    if (!bytes.subarray(0, pngSignature.length).equals(pngSignature) || sha256(bytes) !== snapshot.sha256) {
      fail(`${snapshot.path} isn't the PNG the index lists`)
    }
    return {name: snapshot.path, bytes}
  })
}
