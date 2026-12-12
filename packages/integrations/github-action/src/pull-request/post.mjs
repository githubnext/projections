// The comment command (comment/action.yml): from the compare command's comparison.json alone, it creates or updates
// the one sticky pull request comment, or deletes it when the pull request changes no projection. Images show where
// the publish command committed them (its images output), else the comment links the comparison artifact. It checks
// nothing out, runs nothing from the pull request, and does nothing for a run the pull request has since moved on
// from.
import {appendFileSync, existsSync, readFileSync} from 'node:fs'
import path from 'node:path'
import {gitHub} from '../github.mjs'
import {runPullRequest} from '../run-pull-request.mjs'
import {checkIndex, comparisonComment, comparisonMarker} from './comment.mjs'
import {comparisonIndex, notable} from './lib.mjs'

const environment = process.env
const directory = environment.PROJECTIONS_COMPARISON
if (!directory) throw new Error('PROJECTIONS_COMPARISON must be set')
const repository = environment.GITHUB_REPOSITORY ?? ''
const server = environment.GITHUB_SERVER_URL || 'https://github.com'
const warn = message => console.log(`::warning title=Projections comment::${message}`)
if (!existsSync(path.join(directory, comparisonIndex))) {
  // The compare command skipped this run (it says why), so it uploaded no comparison.
  console.log(`There is no comparison to comment with: ${directory} has no ${comparisonIndex}.`)
  process.exit(0)
}
const index = checkIndex(JSON.parse(readFileSync(path.join(directory, comparisonIndex), 'utf8')))
if (index.repository !== repository) throw new Error(`The comparison is ${index.repository}'s, not ${repository}'s`)
const test = environment.PROJECTIONS_TEST_EVENT_PATH
const event = JSON.parse(readFileSync(test || environment.GITHUB_EVENT_PATH || '', 'utf8'))
const images = environment.PROJECTIONS_IMAGES ? JSON.parse(environment.PROJECTIONS_IMAGES) : undefined
// Testing the comment command: a stand-in for GitHub's API.
const client = gitHub({api: environment.PROJECTIONS_TEST_API_URL || environment.GITHUB_API_URL, repository, token: environment.GH_TOKEN})

// The comparison comes from an artifact: before anything is written, its pull request must be the one GitHub
// associates with the run it compared, at the head that run ran for. On a workflow_run that is the triggering run;
// otherwise the API's record of it (which needs actions: read).
const fail = why => {
  throw new Error(`The comparison can't be commented: ${why}`)
}
if (event.workflow_run && event.workflow_run.id !== index.head.run) fail('it is not of the run that triggered this one')
const run = event.workflow_run ?? (await client.request(`/actions/runs/${index.head.run}`))
if (run.event !== 'pull_request' || run.head_sha !== index.head.head) fail(`it is not of a pull request at the head run ${run.id} ran for`)
const {pull, problem: unbound} = await runPullRequest(client.request, run, index.number)
if (unbound) fail(unbound)
if (pull.head?.sha !== index.head.head) {
  console.log(`Pull request #${index.number} has moved on from ${index.head.head.slice(0, 7)}; its newer run comments.`)
  process.exit(0)
}

/** The sticky comment an earlier run left, if any. */
async function existing() {
  const comments = await client.list(`/issues/${index.number}/comments`, {limit: 30})
  return comments.find(comment => comment.user?.type === 'Bot' && comment.body?.startsWith(comparisonMarker))
}

try {
  const comment = await existing()
  if (!notable(index)) {
    if (comment) await client.request(`/issues/comments/${comment.id}`, {method: 'DELETE'})
    console.log(`Pull request #${index.number} changes no projection${comment ? '; deleted the comment' : ''}.`)
    process.exit(0)
  }
  const runUrl = `${server}/${repository}/actions/runs/${environment.GITHUB_RUN_ID}`
  const body = comparisonComment(index, {images, artifactUrl: environment.PROJECTIONS_ARTIFACT_URL || undefined, runUrl, server})
  // The job's summary shows it too, so a run that can't comment still shows what it found.
  if (environment.GITHUB_STEP_SUMMARY) appendFileSync(environment.GITHUB_STEP_SUMMARY, `${body.slice(comparisonMarker.length + 1)}\n`)
  const payload = JSON.stringify({body})
  if (comment) await client.request(`/issues/comments/${comment.id}`, {method: 'PATCH', body: payload})
  else await client.request(`/issues/${index.number}/comments`, {method: 'POST', body: payload})
  console.log(`${comment ? 'Updated' : 'Created'} the comment on pull request #${index.number}.`)
} catch (error) {
  if (error.status === 403 || error.status === 404) {
    warn(`Could not comment (${error.message}). The job needs pull-requests: write.`)
  } else throw error
}
