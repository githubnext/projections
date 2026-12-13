// Which pull request a workflow run ran for, from GitHub's own records rather than an artifact's say-so: the one the
// publish, compare and comment commands bind a pull request number taken from an artifact to. No dependencies.

/**
 * The pull request `number` (from an artifact) as GitHub has it, when it is the one pull request GitHub associates
 * with `run` (a workflow run, as the API or a workflow_run event gives it): the run's own `pull_requests`, or, for a
 * run from a fork, where that list is empty, the open pull requests from its head repository and branch. Its head
 * repository must be the run's. `{problem}` says why not; anything ambiguous is a problem. The pull request may have
 * moved on from the run's head commit since: callers compare `pull.head.sha` with `run.head_sha` themselves.
 * `request` answers an API route relative to the repository with its JSON (listing open pull requests needs
 * pull-requests: read).
 * @param {(route: string) => Promise<any>} request
 * @param {any} run
 * @param {number} number
 * @returns {Promise<{pull?: any, problem?: string}>}
 */
export async function runPullRequest(request, run, number) {
  const numbers = await associatedPullRequests(request, run)
  if (numbers.length !== 1) return {problem: `run ${run?.id} is associated with ${numbers.length} pull requests, not one`}
  if (numbers[0] !== number) return {problem: `pull request #${number} isn't the one run ${run?.id} ran for`}
  const pull = await request(`/pulls/${number}`)
  if (pull.head?.repo?.full_name !== run?.head_repository?.full_name) {
    return {problem: `pull request #${number}'s head isn't the repository run ${run?.id} ran for`}
  }
  return {pull}
}

/**
 * The numbers of the pull requests GitHub associates with `run`: the run's own `pull_requests`, or, for a run from a
 * fork, where that list is empty, the open pull requests from its head repository and branch.
 * @param {(route: string) => Promise<any>} request
 * @param {any} run
 * @returns {Promise<number[]>}
 */
export async function associatedPullRequests(request, run) {
  const repository = run?.head_repository
  const listed = run?.pull_requests?.length
    ? run.pull_requests
    : (
        await request(
          `/pulls?state=open&per_page=100&head=${encodeURIComponent(`${String(repository?.full_name).split('/')[0]}:${run?.head_branch}`)}`,
        )
      ).filter(pull => pull.head?.repo?.full_name === repository?.full_name)
  return [...new Set(listed.map(pull => pull.number))]
}
