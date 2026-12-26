// A run's artifacts, for the compare command (resolve.mjs): whether a pull request run's can be compared, and, through
// GitHub's API, a run's newest artifact of the projections' name, a pull request's newest run with one, and the base's
// candidate runs, or every artifact they uploaded, in the one order they are tried in. No dependencies.
import {manifestProblem} from './lib.mjs'
import {newestUploadFirst, stackedRuns} from './workflow-runs.mjs'

/**
 * Why pull request run `head`'s artifact, downloaded as `manifest` (undefined when it uploaded none), can't be compared:
 * `{problem, level}` for the compare command to skip with, or none when it can.
 */
export function headProblem(manifest, head, {repository, artifactName}) {
  if (!manifest) return {problem: `run ${head.id} uploaded no ${artifactName} artifact`, level: 'notice'}
  const problem = manifestProblem(manifest, {kind: 'pull-request', repository, run: head.id, head: head.head_sha})
  if (problem) return {problem: `run ${head.id}'s ${artifactName} artifact can't be compared: ${problem}`, level: 'warning'}
  return {}
}

/**
 * The artifact lookups of `client` (github.mjs) for artifacts named `artifactName`.
 * @param {{list: (route: string, options?: any) => Promise<any[]>}} client
 * @param {string} artifactName
 */
export function runArtifacts(client, artifactName) {
  /** Run `id`'s artifacts, each attempt's that uploaded one, newest first. */
  async function every(id) {
    const artifacts = await client.list(`/actions/runs/${id}/artifacts?name=${encodeURIComponent(artifactName)}`, {key: 'artifacts'})
    return artifacts.filter(value => value.name === artifactName && !value.expired).toSorted((a, b) => b.id - a.id)
  }

  /** Run `id`'s newest artifact, or undefined when it uploaded none. */
  async function newest(id) {
    return (await every(id))[0]
  }

  /** Run `id`'s artifact `artifactId`, or its newest when that is undefined; undefined when it uploaded no such one. */
  async function chosen(id, artifactId) {
    if (artifactId === undefined) return newest(id)
    return (await every(id)).find(value => value.id === artifactId)
  }

  /**
   * Pull request `number`'s newest run of `from`'s workflow and branch at `head` with an artifact (a run being re-run
   * keeps its earlier attempt's), or undefined: runs finish in any order, and a pull request run's completion
   * supersedes the comparisons of the runs before it (the caller's concurrency group cancels them), so whichever run's
   * completion is compared compares the newest.
   */
  async function newestRun(from, head, number) {
    const runs = await client.list(`/actions/workflows/${from.workflow_id}/runs?head_sha=${head}&event=pull_request`, {
      key: 'workflow_runs',
      limit: 1,
    })
    const own = {
      revision: head,
      branch: from.head_branch,
      repository: from.head_repository?.full_name,
      workflowId: from.workflow_id,
      number,
    }
    for (const value of stackedRuns(runs, own)) if (await newest(value.id)) return value
    return undefined
  }

  /** `runs` that uploaded an artifact, each with its newest one's ID (`artifact`), newest upload first (the one order). */
  async function inUploadOrder(runs) {
    const withArtifacts = []
    for (const value of runs) {
      const artifact = await newest(value.id)
      if (artifact) withArtifacts.push({...value, artifact: artifact.id})
    }
    return withArtifacts.toSorted(newestUploadFirst)
  }

  /**
   * Every artifact of `runs`, each attempt's (`artifact`, its ID, with its run's fields), newest upload first (the one
   * order): an earlier attempt's may compare what a re-run's doesn't.
   */
  async function everyUpload(runs) {
    const uploads = []
    for (const value of runs) for (const artifact of await every(value.id)) uploads.push({...value, artifact: artifact.id})
    return uploads.toSorted(newestUploadFirst)
  }

  return {chosen, newest, newestRun, inUploadOrder, everyUpload}
}
