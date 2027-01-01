// Whether a release tag's commit is one the release process produced, before a post-release job (move-major-tag.yml,
// tag-go-module.yml, sync-swift-mirror.yml and the publish-*.yml workflows) acts on it: the commit is on the default
// branch or a release/* branch, and the `release` environment approved a deployment of this tag at this commit
// (release-approval.yml's approve job). It catches a release mistake, such as a tag pushed at the wrong commit or a
// publish started by hand for a tag whose release was never approved. It is not a security boundary: it runs from the
// workflow files at the tag's own commit, so the environments' protection rules remain what guards a publish.
//
//   node tools/scripts/release-provenance.mjs TAG
//
// Reads GitHub's API with GH_TOKEN (contents: read and deployments: read) for GITHUB_REPOSITORY. No dependencies: the
// local action runs it with the runner's own Node, before anything is installed.
import {resolve} from 'node:path'
import {setTimeout as sleep} from 'node:timers/promises'
import {fileURLToPath} from 'node:url'

/** The environment whose deployment is a release's human approval (release-approval.yml). */
export const approvalEnvironment = 'release'
/** Branches besides the default one whose commits may be released. */
const releaseBranchPrefix = 'release/'
/** How many times a deployment that hasn't finished is read again, and how long to wait between reads. */
const pendingReads = 6
const pendingWaitMilliseconds = 10_000
/** The most items one API page returns; more deployments of one commit than this is never expected. */
const pageSize = 100
/** Deployment states that are still going and may yet become `success`. */
const pendingStates = new Set(['queued', 'pending', 'in_progress', 'waiting'])

/**
 * Why the release `tag` at `commit` can't be acted on, as a list of sentences; empty when it can.
 * @param {{tag: string, commit: string, branches: {name: string, status: string}[],
 *   deployments: {ref: string, sha: string, state: string | undefined}[]}} facts
 *   `branches`: each branch the commit may be released from, with the compare API's status of `commit...branch`.
 *   `deployments`: the approval environment's deployments of `commit`, each with its newest status's state.
 */
export function provenanceProblems({tag, commit, branches, deployments}) {
  const problems = []
  if (containingBranches(branches).length === 0) {
    const names = branches.map(branch => branch.name).join(', ')
    problems.push(
      `${tag} (${commit}) isn't on ${names}: a release is tagged at a commit on the default branch or a ${releaseBranchPrefix}* branch.`,
    )
  }
  const approved = deployments.some(deployment => deployment.sha === commit && deployment.ref === tag && deployment.state === 'success')
  if (!approved) {
    problems.push(
      `The ${approvalEnvironment} environment has no successful deployment of ${tag} at ${commit}: its release was never approved (release-approval.yml).`,
    )
  }
  return problems
}

/** The branches that contain the commit: the compare API says each is the commit itself or ahead of it. */
export function containingBranches(branches) {
  return branches.filter(branch => branch.status === 'ahead' || branch.status === 'identical').map(branch => branch.name)
}

/**
 * Whether any of `deployments` could still become the approval: not yet successful, but not finished either. One with
 * no status yet (`state` undefined) has only just been created, so it counts as going.
 */
export function approvalPending(facts) {
  const going = deployment => deployment.state === undefined || pendingStates.has(deployment.state)
  return (
    provenanceProblems(facts).length > 0 &&
    facts.deployments.some(deployment => deployment.ref === facts.tag && deployment.sha === facts.commit && going(deployment))
  )
}

/** Reads `path` under the repository from GitHub's API with GH_TOKEN, as JSON; an HTTP failure throws. */
async function githubApi(path) {
  const base = process.env.GITHUB_API_URL ?? 'https://api.github.com'
  const response = await fetch(`${base}/repos/${process.env.GITHUB_REPOSITORY}${path && `/${path}`}`, {
    headers: {
      authorization: `Bearer ${process.env.GH_TOKEN}`,
      accept: 'application/vnd.github+json',
      'x-github-api-version': '2022-11-28',
    },
  })
  if (!response.ok) throw new Error(`GET ${path} failed with HTTP ${response.status}: ${await response.text()}`)
  return response.json()
}

/** The facts provenanceProblems judges, read through `api` (a path under the repository, answered as parsed JSON). */
export async function readFacts(tag, api) {
  const commit = (await api(`commits/${encodeURIComponent(tag)}`)).sha
  const {default_branch: defaultBranch} = await api('')
  const releaseBranches = (await api(`git/matching-refs/heads/${releaseBranchPrefix}`)).map(ref => ref.ref.replace(/^refs\/heads\//u, ''))
  const branches = []
  for (const name of [defaultBranch, ...releaseBranches]) {
    branches.push({name, status: (await api(`compare/${commit}...${encodeURIComponent(name)}`)).status})
  }
  const listed = await api(`deployments?environment=${approvalEnvironment}&sha=${commit}&per_page=${pageSize}`)
  const deployments = []
  for (const deployment of listed) {
    // Statuses come newest first.
    const [newest] = await api(`deployments/${deployment.id}/statuses?per_page=1`)
    deployments.push({ref: deployment.ref, sha: deployment.sha, state: newest?.state})
  }
  return {tag, commit, branches, deployments}
}

/**
 * Reads the facts for `tag`, reading them again while its approval is still going (at most `pendingReads` times, `wait`
 * between reads), and returns the final facts and their problems. `api` and `wait` are GitHub's API and a timer in
 * the script, and fakes in tests; `log` reports each wait.
 */
export async function checkProvenance(tag, {api, wait, log}) {
  let facts = await readFacts(tag, api)
  for (let attempt = 1; attempt < pendingReads && approvalPending(facts); attempt++) {
    log(`The ${approvalEnvironment} deployment of ${tag} hasn't finished; reading it again shortly.`)
    await wait(pendingWaitMilliseconds)
    facts = await readFacts(tag, api)
  }
  return {facts, problems: provenanceProblems(facts)}
}

// Run as a script, not imported.
if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const [tag] = process.argv.slice(2)
  if (!tag) throw new Error('Usage: release-provenance.mjs TAG')
  const {facts, problems} = await checkProvenance(tag, {api: githubApi, wait: sleep, log: console.log})
  for (const problem of problems) console.log(`::error title=Not a released commit::${problem}`)
  if (problems.length > 0) process.exit(1)
  const on = containingBranches(facts.branches).join(', ')
  console.log(`${tag} (${facts.commit}) is on ${on}, and the ${approvalEnvironment} environment approved it.`)
}
