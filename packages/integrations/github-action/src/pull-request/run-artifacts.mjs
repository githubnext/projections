// A run's artifacts, for the compare command (resolve.mjs): whether a pull request run's can be compared, and, through
// GitHub's API, a run's newest artifact of the projections' name, whether one is newer than another, and a pull
// request's newest run with one. No dependencies.
import {manifestProblem} from './lib.mjs'
import {stackedRuns} from './workflow-runs.mjs'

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
  /** Run `id`'s newest artifact, or undefined when it uploaded none. */
  async function newest(id) {
    const artifacts = await client.list(`/actions/runs/${id}/artifacts?name=${encodeURIComponent(artifactName)}`, {key: 'artifacts'})
    return artifacts.filter(value => value.name === artifactName && !value.expired).toSorted((a, b) => b.id - a.id)[0]
  }

  /** Whether run `id` uploaded an artifact after artifact `than` (artifact IDs grow with time). */
  async function newer(id, than = 0) {
    return ((await newest(id))?.id ?? 0) > than
  }

  /**
   * The pull request's newest run of `from`'s workflow at `head` with an artifact (a run being re-run keeps its earlier
   * attempt's), when it is newer than `from`: runs finish in any order, and a pull request run's completion supersedes
   * the comparisons of the runs before it (the caller's concurrency group cancels them), so whichever run's completion
   * is compared compares the newest.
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
    for (const value of stackedRuns(runs, own).filter(entry => entry.id > from.id)) if (await newest(value.id)) return value
    return undefined
  }

  return {newest, newer, newestRun}
}
