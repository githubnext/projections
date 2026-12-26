// The comment command (comment/action.yml): from the compare command's comparison.json alone, it creates or updates
// the one sticky pull request comment, or deletes it when the pull request changes no projection. Images show where
// the publish command committed them (its images output), else the comment links the comparison artifact; with the
// compare command's html-artifact-url, it links the interactive viewers too. It checks
// nothing out, runs nothing from the pull request, and does nothing for a run the pull request has since moved on
// from.
import {appendFileSync, existsSync, readFileSync} from 'node:fs'
import path from 'node:path'
import {gitHub} from '../github.mjs'
import {comparedRun, runPullRequest} from '../run-pull-request.mjs'
import {prArtifactLinks} from './artifacts.mjs'
import {baseState} from './base-state.mjs'
import {checkIndex, comparisonComment, comparisonMarker, shownState} from './comment.mjs'
import {comparisonIdentity, shownIdentity} from './identity.mjs'
import {baseRunPages, comparisonIndex, notable, stackedRuns} from './lib.mjs'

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
// The images step (pull-request-images.yml): only adds images to the comment this comparison wrote.
const imagesOnly = environment.PROJECTIONS_IMAGES_ONLY === 'true'
const workflowRun = /^\d{1,20}$/u.test(environment.GITHUB_RUN_ID ?? '') ? environment.GITHUB_RUN_ID : undefined
// Testing the comment command: a stand-in for GitHub's API.
const client = gitHub({api: environment.PROJECTIONS_TEST_API_URL || environment.GITHUB_API_URL, repository, token: environment.GH_TOKEN})

// The comparison comes from an artifact: before anything is written, its pull request must be the one GitHub
// associates with the run it compared, at the head that run ran for: the triggering pull request run, or otherwise the
// API's record of it (which needs actions: read).
const fail = why => {
  throw new Error(`The comparison can't be commented: ${why}`)
}
// A pull request's run that triggered this one is the compared run; a base branch run's completion, or that of this
// repository's pull request run below the compared one in a stack, triggers the comparison of other runs, read from the
// API.
const {run, problem: untriggered} = await comparedRun(client.request, event, index.head.run, repository)
if (untriggered) fail(untriggered)
if (run.event !== 'pull_request' || run.head_sha !== index.head.head) fail(`it is not of a pull request at the head run ${run.id} ran for`)
const {pull, problem: unbound} = await runPullRequest(client.request, run, index.number)
if (unbound) fail(unbound)
if (pull.head?.sha !== index.head.head) {
  console.log(`Pull request #${index.number} has moved on from ${index.head.head.slice(0, 7)}; its newer run comments.`)
  process.exit(0)
}

/**
 * Whether the compared run's workflow has completed a push run of the base branch for the compared base commit since
 * the comparison (one it didn't see finished), as GitHub's API has it: that run's completion compares the head again.
 * In a stack (`base.stacked`), so does a run of the pull request below at that commit, as resolve.mjs counts them.
 * Without actions: read (a comment job the pull request's run triggered needs only pull-requests: write), it can't
 * tell, and the comparison comments.
 */
async function baseRunFinishedSince() {
  const events = index.base.stacked ? ['push', 'pull_request'] : ['push']
  const runs = []
  try {
    for (const name of events) {
      runs.push(
        ...(await client.list(`/actions/workflows/${run.workflow_id}/runs?head_sha=${index.base.revision}&event=${name}`, {
          key: 'workflow_runs',
          limit: baseRunPages,
        })),
      )
    }
  } catch (error) {
    if (error.status === 403 || error.status === 404) return false
    throw error
  }
  const seen = new Set([index.base.run, ...(index.base.finished ?? [])])
  const workflowId = run.workflow_id
  const pushed = runs.filter(
    value =>
      value.event === 'push' &&
      value.workflow_id === workflowId &&
      value.head_sha === index.base.revision &&
      value.head_branch === index.base.ref &&
      value.head_repository?.full_name === repository,
  )
  // The pull request below's runs, as resolve.mjs counted them into `finished`.
  const below = index.base.stacked
    ? stackedRuns(runs, {revision: index.base.revision, branch: index.base.ref, repository, workflowId, number: index.base.stacked})
    : []
  return [...pushed, ...below].some(value => value.status === 'completed' && !seen.has(value.id))
}

/** The sticky comment an earlier run left, if any. */
async function existing() {
  const comments = await client.list(`/issues/${index.number}/comments`, {limit: 30})
  return comments.find(comment => comment.user?.type === 'Bot' && comment.body?.startsWith(comparisonMarker))
}

/**
 * The links a recorded comment showed, each checked as the comment job would have made it: an artifact of a run of this
 * repository, and each pull request artifact of this pull request.
 */
function recordedLinks(links) {
  const runs = `${server}/${repository}/actions/runs/`
  const artifact = value =>
    typeof value === 'string' && new RegExp(`^${escaped(runs)}\\d+/artifacts/\\d+$`, 'u').test(value) ? value : undefined
  const pulls = `${server}/${repository}/pull/${index.number}/artifacts/`
  const prArtifacts = Object.create(null)
  for (const [id, url] of Object.entries(links.prArtifacts ?? {})) {
    if (typeof url === 'string' && new RegExp(`^${escaped(pulls)}\\d+$`, 'u').test(url)) prArtifacts[id] = url
  }
  return {artifactUrl: artifact(links.artifactUrl), htmlArtifactUrl: artifact(links.htmlArtifactUrl), prArtifacts}
}

/** `text` matched literally in a regular expression. */
function escaped(text) {
  return text.replaceAll(/[.*+?^${}()|[\]\\]/gu, '\\$&')
}

/**
 * The images step: shows the comment this comparison wrote again, with the images publish committed. It never creates,
 * deletes or replaces another comparison's comment: a newer run's, or one this comparison didn't write.
 */
async function addImages(comment) {
  const shown = shownIdentity(comment?.body)
  if (!comment || !workflowRun || shown?.run !== workflowRun || shown.compared !== String(index.head.run)) {
    console.log(
      `The comment on pull request #${index.number} isn't this comparison's (another replaced it, or there is none); left as it is.`,
    )
    return
  }
  if (!images || !Object.keys(images).length) {
    console.log(`There are no published images to add to the comment on pull request #${index.number}.`)
    return
  }
  const links = recordedLinks(shown.links)
  const body = comparisonComment(index, {
    images,
    ...links,
    runUrl: `${server}/${repository}/actions/runs/${workflowRun}`,
    server,
    identity: comparisonIdentity({run: workflowRun, compared: index.head.run, links}),
  })
  await client.request(`/issues/comments/${comment.id}`, {method: 'PATCH', body: JSON.stringify({body})})
  console.log(`Added the images to the comment on pull request #${index.number}.`)
}

try {
  const comment = await existing()
  if (imagesOnly) {
    await addImages(comment)
    process.exit(0)
  }
  if (!notable(index)) {
    if (comment) await client.request(`/issues/comments/${comment.id}`, {method: 'DELETE'})
    console.log(`Pull request #${index.number} changes no projection${comment ? '; deleted the comment' : ''}.`)
    process.exit(0)
  }
  // A pull request's run and its base branch's run can each compare the same head, in either order: a comparison still
  // waiting for the base never replaces one that has compared it.
  const shown = shownState(comment?.body)
  if (index.base.missing && shown?.head === index.head.head && shown.base !== 'missing') {
    console.log(
      `The comment on pull request #${index.number} already compares ${index.head.head.slice(0, 7)} with its base; left as it is.`,
    )
    process.exit(0)
  }
  // The base branch moved on past the commit the compared run merged into: that only corrects a comment still waiting
  // on this head, which would otherwise promise a comparison that won't come. It never replaces a comparison, nor
  // comments where there was none.
  if (index.base.moved && !(shown?.head === index.head.head && shown.base === 'missing')) {
    console.log(`The comment on pull request #${index.number} isn't waiting on ${index.head.head.slice(0, 7)}'s base; left as it is.`)
    process.exit(0)
  }
  // An incomplete comparison never replaces one that compared every projection.
  const partial = baseState(index) === 'partial'
  if (partial && shown?.head === index.head.head && !['missing', 'partial'].includes(shown.base)) {
    console.log(`The comment on pull request #${index.number} already compares all of ${index.head.head.slice(0, 7)}; left as it is.`)
    process.exit(0)
  }
  // Waiting for a base branch run that has finished since, or partial when one may have: that run's comparison
  // comments, even after one that found no change deleted the comment. A moved base is never compared again; the check
  // above applies to it instead.
  if (((index.base.missing && !index.base.moved) || partial) && (await baseRunFinishedSince())) {
    console.log(`A run for the base commit ${index.base.revision.slice(0, 7)} has finished since; its comparison comments.`)
    process.exit(0)
  }
  const runUrl = `${server}/${repository}/actions/runs/${environment.GITHUB_RUN_ID}`
  const links = {
    artifactUrl: environment.PROJECTIONS_ARTIFACT_URL || undefined,
    htmlArtifactUrl: environment.PROJECTIONS_HTML_ARTIFACT_URL || undefined,
    prArtifacts: prArtifactLinks(environment.PROJECTIONS_PR_ARTIFACTS, {server, repository, number: index.number}),
  }
  const identity = workflowRun ? comparisonIdentity({run: workflowRun, compared: index.head.run, links}) : undefined
  const body = comparisonComment(index, {images, ...links, runUrl, server, identity})
  // The job's summary shows it too, so a run that can't comment still shows what it found: without its hidden lines.
  const shownLines = body.split('\n').filter(line => !/^<!-- projections:[\w-]+[ >]/u.test(line))
  if (environment.GITHUB_STEP_SUMMARY) appendFileSync(environment.GITHUB_STEP_SUMMARY, `${shownLines.join('\n')}\n`)
  const payload = JSON.stringify({body})
  if (comment) await client.request(`/issues/comments/${comment.id}`, {method: 'PATCH', body: payload})
  else await client.request(`/issues/${index.number}/comments`, {method: 'POST', body: payload})
  console.log(`${comment ? 'Updated' : 'Created'} the comment on pull request #${index.number}.`)
} catch (error) {
  if (error.status === 403 || error.status === 404) {
    warn(`Could not comment (${error.message}). The job needs pull-requests: write.`)
  } else throw error
}
