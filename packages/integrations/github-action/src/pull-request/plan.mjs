// The pull request workflow's plan (.github/workflows/pull-request.yml): which pull request runs to compare, from the
// workflow_run event and GitHub's API alone. It reads no artifact and checks nothing out.
//
// - A pull request's run completed: compare that run.
// - A push run of a base branch completed: the comparisons waiting on its artifact can now be made. Compare, for each
//   open pull request into that branch, its newest completed pull_request run of the same workflow at its current head
//   (a pull request that has moved on is left to its newer run), when its merge commit, as GitHub has it, merges into
//   the pushed commit and GitHub doesn't record that run's base as another commit. The cap applies only to those.
//   compare's expected-base checks again: it never compares with another ancestor.
import {appendFileSync, readFileSync} from 'node:fs'
import {gitHub} from '../github.mjs'
import {commitSha} from '../lib.mjs'
import {annotation, maxFanOut, mergeParents, openPullPages} from './lib.mjs'

const environment = process.env
const output = (name, value) => {
  if (environment.GITHUB_OUTPUT) appendFileSync(environment.GITHUB_OUTPUT, `${name}=${value}\n`)
}
const repository = environment.GITHUB_REPOSITORY ?? ''
// Testing the plan: another event and a stand-in for GitHub's API.
const event = JSON.parse(readFileSync(environment.PROJECTIONS_TEST_EVENT_PATH || environment.GITHUB_EVENT_PATH || '', 'utf8'))
const client = gitHub({api: environment.PROJECTIONS_TEST_API_URL || environment.GITHUB_API_URL, repository, token: environment.GH_TOKEN})
const triggering = event.workflow_run
if (!triggering) throw new Error('The pull request workflow plans on workflow_run events')
if (triggering.repository?.full_name !== repository) throw new Error(`Run ${triggering.id} isn't ${repository}'s`)

/** Plans `runs` ({run, number}) to compare, each only if its merge commit merges into `base` when there is one. */
function plan(runs, base = '') {
  output('runs', JSON.stringify(runs))
  output('expected-base', base)
  output('count', runs.length)
  console.log(runs.length ? `Comparing ${runs.map(({run}) => `run ${run}`).join(', ')}` : 'Nothing to compare')
  process.exit(0)
}

if (triggering.event === 'pull_request') plan([{run: triggering.id}])
// A fork's push never triggers this repository's workflow_run; only this repository's branches are bases.
if (triggering.event !== 'push' || triggering.head_repository?.full_name !== repository) plan([])

const branch = triggering.head_branch
const base = triggering.head_sha
const pulls = await client.list(`/pulls?state=open&base=${encodeURIComponent(branch)}&sort=updated&direction=desc`, {
  limit: openPullPages,
})
const planned = []

/** Whether `pull`'s merge commit, as GitHub has it now, merges its head into `commit`. */
async function mergesInto(pull, commit) {
  if (!commitSha.test(pull.merge_commit_sha ?? '')) return false
  try {
    return mergeParents(await client.request(`/commits/${pull.merge_commit_sha}`), pull.head?.sha) === commit
  } catch (error) {
    // GitHub no longer has it: the pull request moved on since it was listed, and its newer run compares it.
    if ([404, 422].includes(error.status)) return false
    throw error
  }
}

for (const pull of pulls) {
  if (planned.length === maxFanOut) {
    console.log(
      annotation(
        'notice',
        'Projections pull request comparison',
        `Comparing the ${maxFanOut} most recently updated of ${pulls.length} open pull requests into ${branch}; the rest compare on their next run.`,
      ),
    )
    break
  }
  const head = pull.head?.sha
  // Only a pull request whose merge commit merges into the pushed commit, as GitHub has it, is waiting on this run:
  // the rest, from forks too, never take a place in the plan.
  if (!(await mergesInto(pull, base))) continue
  // This workflow's runs alone, so others' can't crowd them out of the page.
  const runs = await client.list(`/actions/workflows/${triggering.workflow_id}/runs?head_sha=${head}&event=pull_request&status=completed`, {
    key: 'workflow_runs',
    limit: 1,
  })
  // This pull request's: its head repository and branch, and its number where the run lists its pull requests (a run
  // from a fork lists none), so two pull requests at one commit never share a run.
  const [newest] = runs
    .filter(
      run =>
        run.workflow_id === triggering.workflow_id &&
        run.event === 'pull_request' &&
        run.status === 'completed' &&
        run.head_sha === head &&
        run.head_branch === pull.head?.ref &&
        run.head_repository?.full_name === pull.head?.repo?.full_name &&
        (!run.pull_requests?.length || run.pull_requests.some(value => value.number === pull.number)),
    )
    .toSorted((a, b) => b.id - a.id)
  // No completed run at its head: that run compares when it completes.
  if (!newest) continue
  // GitHub's record of the base the run merged into, when it has one: a run that merged into another commit isn't
  // waiting on this one.
  const recorded = newest.pull_requests?.find(value => value.number === pull.number)?.base?.sha
  if (recorded && recorded !== base) continue
  planned.push({run: newest.id, number: pull.number})
}
plan(planned, base)
