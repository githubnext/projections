// The compare command's base in a stack (resolve.mjs): where the base branch is the head of another open pull request,
// whose runs are pull_request runs, never push runs, that pull request's run stands in for the base branch's push run,
// but only when it projected exactly the base commit's files. No dependencies.
import {runPullRequest} from '../run-pull-request.mjs'
import {baseRunPages, manifestProblem, stackedRuns} from './lib.mjs'

/**
 * A commit's tree, as GitHub's Git database has it, or undefined when GitHub doesn't have the commit or the token can't
 * read it (it needs contents: read).
 */
async function treeOf(client, commit) {
  try {
    return (await client.request(`/git/commits/${commit}`)).tree?.sha
  } catch (error) {
    if ([403, 404, 422].includes(error.status)) return undefined
    throw error
  }
}

/**
 * The base artifact of a stacked pull request, whose base branch (`branch`, at the commit `base`) is the head of the
 * pull request below. That pull request's run projected the base commit's files exactly when the merge commit it
 * projected has the base commit's tree (that pull request is up to date with its own base): its artifact is then the
 * base's. The pull request below must be the one open pull request from the base branch in `repository`, and its run
 * that repository's, bound to it as every compared run is: a fork's run, whose artifact anyone could have written, is
 * never a base, and anything ambiguous is refused.
 *
 * `lower` is the pull request below's number, when there is one (no open pull request in `repository` with the base
 * branch as its head leaves everything else out but an empty `finished`), `run` and `manifest` the run whose artifact
 * (downloaded into `directory` by `download`) is the base's, `pending` says one of its runs hasn't finished,
 * `finished` lists those that had, and `reason` says why none is the base.
 * @param {{client: any, download: (id: number, directory: string) => Promise<any>, directory: string, repository: string,
 *   artifactName: string, run: any, branch: string, base: string}} context
 * @returns {Promise<{lower?: number, run?: number, manifest?: any, pending?: boolean, finished: number[],
 *   reason?: string}>}
 */
export async function stackedBase({client, download, directory, repository, artifactName, run, branch, base}) {
  const short = base.slice(0, 7)
  const owner = repository.split('/')[0]
  const open = await client.list(`/pulls?state=open&head=${encodeURIComponent(`${owner}:${branch}`)}`, {limit: 1})
  const lowers = open.filter(value => value.head?.ref === branch && value.head?.repo?.full_name === repository)
  if (lowers.length === 0) return {finished: []}
  if (lowers.length > 1) {
    const numbers = lowers.map(value => `#${value.number}`).join(', ')
    return {
      finished: [],
      reason:
        `the base branch (${branch}) is the head of ${lowers.length} open pull requests (${numbers}), so none of their runs ` +
        `is taken as its commit ${short}'s. This comment updates when a push run of ${branch} uploads a ${artifactName} ` +
        'artifact for it.',
    }
  }
  const [{number: lower, base: lowerBase}] = lowers
  const runs = await client.list(`/actions/workflows/${run.workflow_id}/runs?head_sha=${base}&event=pull_request`, {
    key: 'workflow_runs',
    limit: baseRunPages,
  })
  const candidates = stackedRuns(runs, {revision: base, branch, repository, workflowId: run.workflow_id, number: lower})
  const completed = candidates.filter(value => value.status === 'completed')
  const result = {lower, finished: completed.map(value => value.id), pending: completed.length < candidates.length}
  let outdated
  let expected
  for (const candidate of completed) {
    const manifest = await download(candidate.id, directory)
    if (!manifest || manifestProblem(manifest, {kind: 'pull-request', repository, run: candidate.id, head: base})) continue
    if (manifest.subject.number !== lower || (await runPullRequest(client.request, candidate, lower)).problem) continue
    // An unknown tree (GitHub no longer has the merge commit, or the token can't read it) proves nothing either way.
    expected ??= await treeOf(client, base)
    const merged = await treeOf(client, manifest.subject.revision)
    if (merged === undefined || expected === undefined) continue
    if (merged === expected) return {...result, run: candidate.id, manifest}
    outdated ??= {run: candidate.id, revision: manifest.subject.revision}
  }
  const described = `pull request #${lower} below it, whose head is the base branch (${branch}),`
  if (outdated) {
    const trunk = lowerBase?.ref ?? 'its base'
    return {
      ...result,
      reason:
        `${described} isn't up to date with ${trunk}: its run ${outdated.run} projected the merge commit ` +
        `${outdated.revision.slice(0, 7)}, whose files aren't those of ${branch}'s commit ${short}, so its artifact isn't ` +
        `the base's. Rebase the stack onto ${trunk} (or update #${lower} with it), then push to this pull request or ` +
        're-run its workflow to compare it.',
    }
  }
  if (result.pending) {
    return {...result, reason: `the run of ${described} hasn't finished for its commit ${short}. This comment updates when it does.`}
  }
  return {
    ...result,
    reason:
      `no run of the base branch (${branch}), nor of pull request #${lower} whose head it is, has uploaded a ` +
      `${artifactName} artifact for its commit ${short} yet. This comment updates when one does.`,
  }
}
