// The publish command (publish/action.yml): commits the snapshots a Projections run rendered through the GitHub API.
// On a push to the default branch, into `path` on that branch (or on the dedicated `branch`), for example to embed
// them in a README; on a pull request, with `branch`, under `pull/<number>/` on that dedicated branch, so a comment
// can show them. Commits are skipped when nothing changed. Nothing here runs repository code or Git, and no Git
// credentials are written to disk.
//
// The Projections Action runs it too, for its deprecated snapshots-commit and snapshots-branch inputs, until they are
// removed: INPUT_SNAPSHOTS_COMMIT is set only there.
import {appendFileSync, existsSync, readFileSync, statSync} from 'node:fs'
import path from 'node:path'
import {gitBlobSha, snapshotIndex} from './lib.mjs'
import {checkSnapshots, deprecatedPublishNames, deprecatedPublishOptions, publishTarget, subjectProblem} from './publish-target.mjs'
import {runPullRequest} from './run-pull-request.mjs'

const environment = process.env
const output = (name, value) => {
  if (environment.GITHUB_OUTPUT) appendFileSync(environment.GITHUB_OUTPUT, `${name}=${value}\n`)
}
const warn = message => console.log(`::warning title=Projections snapshots::${message}`)
const directory = environment.PROJECTIONS_SNAPSHOTS
if (!directory) throw new Error('PROJECTIONS_SNAPSHOTS must be set')
if (!existsSync(path.join(directory, snapshotIndex))) {
  console.log(`::notice title=Projections snapshots::No snapshots to commit: ${directory} has no ${snapshotIndex}. Did the run render any?`)
  process.exit(0)
}
const index = JSON.parse(readFileSync(path.join(directory, snapshotIndex), 'utf8'))
// Testing the publish command: another event, in place of the workflow's own.
const test = environment.PROJECTIONS_TEST_EVENT_PATH
const event = JSON.parse(readFileSync(test || environment.GITHUB_EVENT_PATH, 'utf8'))
const eventName = test ? environment.PROJECTIONS_TEST_EVENT_NAME : environment.GITHUB_EVENT_NAME
const repository = environment.GITHUB_REPOSITORY ?? ''

// Testing the publish command: a stand-in for GitHub's API.
const api = `${environment.PROJECTIONS_TEST_API_URL || environment.GITHUB_API_URL || 'https://api.github.com'}/repos/${repository}`
const headers = {
  authorization: `Bearer ${environment.GH_TOKEN}`,
  accept: 'application/vnd.github+json',
  'x-github-api-version': '2022-11-28',
  'content-type': 'application/json',
}
async function request(route, init = {}) {
  const response = await fetch(`${api}${route}`, {...init, headers})
  if (!response.ok) {
    const error = new Error(`GitHub returned ${response.status} for ${init.method ?? 'GET'} ${route.split('?')[0]}`)
    error.status = response.status
    throw error
  }
  return response.json()
}
const encode = value => value.split('/').map(encodeURIComponent).join('/')

// The pull request run the snapshots are of, on a workflow_run: the triggering run, or, with run-id (a comparison a
// base branch run's completion triggered), that run as GitHub's API has it.
const runId = environment.INPUT_RUN_ID ?? ''
if (runId && (eventName !== 'workflow_run' || !/^[1-9]\d{0,18}$/u.test(runId))) {
  throw new Error(`run-id names the compared pull request run on a workflow_run event, not ${JSON.stringify(runId)} on ${eventName}`)
}
const runEvent = runId ? {...event, workflow_run: await request(`/actions/runs/${runId}`)} : event

/** The target from the publish command's inputs, or from the Action's deprecated ones. */
function target() {
  if (environment.INPUT_SNAPSHOTS_COMMIT === undefined) {
    const options = {branch: environment.INPUT_BRANCH, path: environment.INPUT_PATH, message: environment.INPUT_MESSAGE, of: index.of}
    return publishTarget(index.subject, runEvent, options, repository)
  }
  const options = deprecatedPublishOptions(index.subject, {
    commit: environment.INPUT_SNAPSHOTS_COMMIT === 'true',
    path: environment.INPUT_SNAPSHOTS_PATH,
    branch: environment.INPUT_SNAPSHOTS_BRANCH,
    message: environment.INPUT_SNAPSHOTS_COMMIT_MESSAGE,
  })
  return options.reason ? options : publishTarget(index.subject, runEvent, options, repository, deprecatedPublishNames)
}

// Checked before anything is committed: they may come from an artifact another job uploaded.
const snapshots = checkSnapshots(
  index,
  name => readFileSync(path.join(directory, name)),
  name => statSync(path.join(directory, name)).size,
)
const problem = subjectProblem(index.subject, eventName, runEvent)
if (problem) throw new Error(`These snapshots can't be published from this run: ${problem}`)
const destination = target()
if (!destination.branch) {
  console.log(`Snapshots are not committed: ${destination.reason}.`)
  process.exit(0)
}
if (!snapshots.length) {
  console.log('There are no snapshots to commit.')
  process.exit(0)
}

/** The branch's head commit, or undefined when it doesn't exist. */
async function head(branch) {
  try {
    return (await request(`/git/ref/heads/${encode(branch)}`)).object.sha
  } catch (error) {
    if (error.status === 404) return undefined
    throw error
  }
}

/** The blob ID of a committed file, or undefined. */
async function committed(file, commit) {
  try {
    const value = await request(`/contents/${encode(file)}?ref=${commit}`)
    return Array.isArray(value) ? undefined : value.sha
  } catch (error) {
    if (error.status === 404) return undefined
    throw error
  }
}

// On a workflow_run, the pull request the snapshots name comes from an artifact. It must be the one pull request
// GitHub associates with the triggering run (the run's own list, or, from a fork, where that list is empty, the open
// pull requests from its head branch), at the head the run ran for, and the branch committed to is neither of its
// branches. Anything ambiguous publishes nothing.
if (eventName === 'workflow_run') {
  const run = runEvent.workflow_run
  const fail = why => {
    throw new Error(`These snapshots can't be published from this run: ${why}`)
  }
  if (run?.event !== 'pull_request' || run.repository?.full_name !== repository) {
    fail(`run ${run?.id} isn't a pull request run of ${repository}`)
  }
  const {pull, problem: unbound} = await runPullRequest(request, run, index.subject.number)
  if (unbound) fail(unbound)
  if (pull.head?.sha !== run.head_sha) {
    console.log(`Pull request #${index.subject.number} has moved on from ${run.head_sha.slice(0, 7)}; its newer run publishes.`)
    process.exit(0)
  }
  if ([pull.base?.ref, pull.head?.ref].includes(destination.branch)) {
    fail(`${destination.branch} is pull request #${index.subject.number}'s own branch, not a dedicated one`)
  }
}

try {
  const files = snapshots.map(snapshot => ({...snapshot, path: `${destination.directory}/${snapshot.name}`}))
  let parent = await head(destination.branch)
  if (destination.expected && parent !== destination.expected) {
    warn(`${destination.branch} moved on from ${destination.expected.slice(0, 7)}; a later run will commit newer snapshots.`)
    process.exit(0)
  }
  if (!parent && !destination.orphan) throw new Error(`Branch ${destination.branch} does not exist`)
  const changed = []
  for (const file of files) {
    if (!parent || (await committed(file.path, parent)) !== gitBlobSha(file.bytes)) changed.push(file)
  }
  if (changed.length) {
    const tree = parent ? (await request(`/git/commits/${parent}`)).tree.sha : undefined
    const entries = []
    for (const file of changed) {
      const blob = await request('/git/blobs', {
        method: 'POST',
        body: JSON.stringify({content: file.bytes.toString('base64'), encoding: 'base64'}),
      })
      entries.push({path: file.path, mode: '100644', type: 'blob', sha: blob.sha})
    }
    const created = await request('/git/trees', {method: 'POST', body: JSON.stringify({...(tree ? {base_tree: tree} : {}), tree: entries})})
    const commit = await request('/git/commits', {
      method: 'POST',
      body: JSON.stringify({message: destination.message, tree: created.sha, parents: parent ? [parent] : []}),
    })
    if (parent) {
      // Never forced: a concurrent push wins, and this run's snapshots are dropped.
      await request(`/git/refs/heads/${encode(destination.branch)}`, {
        method: 'PATCH',
        body: JSON.stringify({sha: commit.sha, force: false}),
      })
    } else {
      await request('/git/refs', {method: 'POST', body: JSON.stringify({ref: `refs/heads/${destination.branch}`, sha: commit.sha})})
    }
    parent = commit.sha
    console.log(`Committed ${changed.length} snapshot(s) to ${destination.branch} as ${commit.sha.slice(0, 7)}.`)
  } else console.log(`The snapshots on ${destination.branch} are unchanged.`)
  // Pinned to the commit, so an updated comment never shows another run's images.
  const server = environment.GITHUB_SERVER_URL || 'https://github.com'
  const images = Object.fromEntries(files.map(file => [file.name, `${server}/${repository}/raw/${parent}/${encode(file.path)}`]))
  output('commit', parent)
  output('images', JSON.stringify(images))
} catch (error) {
  // A read-only token (pull requests from forks, or no contents: write) or a concurrent push.
  if ([403, 404, 409, 422].includes(error.status)) {
    warn(`Could not commit the snapshots (${error.message}). The workflow needs contents: write; they remain in the snapshots artifact.`)
  } else throw error
}
