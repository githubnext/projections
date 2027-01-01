// Privileged-trigger rule (decision 0128): a workflow that runs on `pull_request_target` or `workflow_run` runs the
// default branch's workflow with the base repository's token and secrets on a pull request's behalf, a fork's
// included, so a mistake in one can hand them to code or input that pull request controls. Fails on any such trigger
// that .github/privileged-triggers.yaml doesn't list, each entry with the workflow, the trigger and why it needs it;
// an entry that no longer matches fails too.
import {readFileSync, readdirSync} from 'node:fs'
import {join} from 'node:path'
import {fileURLToPath} from 'node:url'
import {parse} from 'yaml'

/** The events that run a workflow with the base repository's privileges on a pull request's behalf. */
export const privileged = ['pull_request_target', 'workflow_run']

/** The events a workflow's `on` names, whichever of its forms it takes: one event, a list or a mapping. */
export function triggers(workflow) {
  const on = workflow?.on
  if (typeof on === 'string') return [on]
  else if (Array.isArray(on)) return on
  else if (on && typeof on === 'object') return Object.keys(on)
  else return []
}

/**
 * The privileged triggers in `workflows` (each `{file, source}`) that `allowed` (each `{workflow, trigger, reason}`)
 * doesn't list, and the entries of `allowed` that are stale or unexplained.
 */
export function check(workflows, allowed) {
  const key = (file, trigger) => `${file}\0${trigger}`
  const found = workflows.flatMap(({file, source}) =>
    triggers(parse(source))
      .filter(trigger => privileged.includes(trigger))
      .map(trigger => ({file, trigger})),
  )
  const listed = new Set(allowed.map(entry => key(entry.workflow, entry.trigger)))
  const present = new Set(found.map(({file, trigger}) => key(file, trigger)))
  return {
    unlisted: found.filter(({file, trigger}) => !listed.has(key(file, trigger))),
    stale: allowed.filter(entry => !present.has(key(entry.workflow, entry.trigger))),
    unexplained: allowed.filter(entry => typeof entry.reason !== 'string' || entry.reason.trim() === ''),
  }
}

if (import.meta.main) {
  const root = fileURLToPath(new URL('../../', import.meta.url))
  const directory = '.github/workflows'
  const workflows = readdirSync(join(root, directory))
    .filter(name => /\.ya?ml$/u.test(name))
    .map(name => ({file: `${directory}/${name}`, source: readFileSync(join(root, directory, name), 'utf8')}))
  const list = '.github/privileged-triggers.yaml'
  const allowed = parse(readFileSync(join(root, list), 'utf8'))?.allow ?? []
  const {unlisted, stale, unexplained} = check(workflows, allowed)
  const problems = [
    ...unlisted.map(({file, trigger}) => `${file}: runs on ${trigger}, which ${list} doesn't list`),
    ...stale.map(({workflow, trigger}) => `${list}: ${workflow} no longer runs on ${trigger}; remove the entry`),
    ...unexplained.map(({workflow, trigger}) => `${list}: ${workflow}'s ${trigger} entry gives no reason`),
  ]
  if (problems.length) {
    throw new Error(
      `A workflow runs on ${privileged.join(' or ')} only with a reason in ${list} (decision 0128): use another trigger, such as a schedule, or list it with why it needs one:\n${problems.join('\n')}`,
    )
  }
  console.log(
    `Workflow triggers: ${workflows.length} workflows run on ${privileged.join(' or ')} only where ${list} lists them (${allowed.length})`,
  )
}
