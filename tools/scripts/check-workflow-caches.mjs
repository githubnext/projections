// Credentialed-cache rule: a job that holds credentials (an environment, a token that can write, or a secret) restores
// no cache. A cache is shared across the repository's runs, pull requests' included, so what one run saves another
// restores, and a job that restored it would run what it holds with those credentials. So in such a job no step
// restores or saves a cache (actions/cache, Swatinem/rust-cache and any other cache action), and every setup action
// that can cache sets its caching off explicitly, never relying on a default that a later version, or a field added to
// package.json, can turn on. It follows each job into the local composite actions and the reusable workflows it runs;
// another repository's action is held, by its name, to the table in check-workflow-caches/setups.mjs.
//
// Pull-request rule: a job a pull request runs saves no cache (check-workflow-caches/pull-requests.mjs).
import {existsSync, readFileSync, readdirSync} from 'node:fs'
import {join} from 'node:path'
import {fileURLToPath} from 'node:url'
import {LineCounter, parseDocument} from 'yaml'
import {secretsRead} from './check-workflow-caches/secrets.mjs'
import {actionName, violations} from './check-workflow-caches/setups.mjs'
import {offOnPullRequests, pullRequestSaves, runsOnPullRequests} from './check-workflow-caches/pull-requests.mjs'

/** The scopes `permissions` lets the token write: `*` for write-all. */
export function writable(permissions) {
  if (permissions === 'write-all') return ['*']
  else if (permissions && typeof permissions === 'object') {
    return Object.entries(permissions)
      .filter(([, level]) => level === 'write')
      .map(([scope]) => scope)
  } else {
    return []
  }
}

/** The workflow-level `env` values `job` gets: those its own `env` doesn't set again. */
function workflowEnv(job, workflow) {
  const own = job.env && typeof job.env === 'object' ? job.env : {}
  return Object.entries(workflow.env && typeof workflow.env === 'object' ? workflow.env : {}).filter(([key]) => !Object.hasOwn(own, key))
}

/**
 * The permissions `job`'s token has: its own, else its workflow's, else `inherited`'s, those of the job that calls its
 * workflow. Undefined when none sets any: outside a call, the repository's default, which may write.
 */
function permissionsOf(job, workflow, inherited) {
  if ('permissions' in job) return {permissions: job.permissions, set: true}
  else if ('permissions' in workflow) return {permissions: workflow.permissions, set: true}
  else return {permissions: inherited.permissions, set: inherited.permissions !== undefined, from: inherited.caller}
}

/**
 * Why `job` holds credentials, or undefined when it doesn't: it runs in an environment, its token can write (or may,
 * when nothing sets its permissions), or it reads a secret, in its own expressions or its workflow's `env`. `inherited` is the calling job's permissions and name, for a
 * job in a reusable workflow.
 */
export function credentials(job, workflow = {}, inherited = {}) {
  const {permissions, set, from} = permissionsOf(job, workflow, inherited)
  const via = from === undefined ? '' : `, from ${from}`
  const scopes = writable(permissions)
  const secrets = secretsRead(job, workflowEnv(job, workflow))
  if (job.environment !== undefined) {
    const environment = typeof job.environment === 'object' ? job.environment.name : job.environment
    return `it runs in the ${environment} environment`
  } else if (!set) return `nothing sets its permissions${via}, so its token has the repository's default, which may write`
  else if (scopes.length) return `its token can write ${scopes.join(', ')}${via}`
  else if (secrets.length) return `it reads ${secrets.join(', ')}`
  else return undefined
}

/** The events a workflow's `on` names, whichever of its forms it takes. */
function triggers(workflow) {
  const on = workflow?.on
  if (typeof on === 'string') return [on]
  else if (Array.isArray(on)) return on
  else if (on && typeof on === 'object') return Object.keys(on)
  else return []
}

/** The repository directory of a local `uses:` (`./path` or `$/path`; '' for the root), or undefined for another's. */
export function localPath(uses) {
  const [, path] = /^[.$]\/(.*?)\/?$/u.exec(uses) ?? []
  return path
}

/** A local action's metadata file in `directory`: action.yml or action.yaml. */
function actionFiles(directory) {
  const prefix = directory === '' ? '' : `${directory}/`
  return [`${prefix}action.yml`, `${prefix}action.yaml`]
}

/**
 * Every violation across `workflows` (their paths from the repository root), as `{file, line, message}`. `read(path)`
 * is a file's text, or undefined when there is none.
 */
export function check(workflows, read) {
  const parsed = new Map()
  const load = file => {
    if (!parsed.has(file)) {
      const source = read(file)
      const lines = new LineCounter()
      const document = source === undefined ? undefined : parseDocument(source, {lineCounter: lines})
      parsed.set(file, document && {document, lines, value: document.toJS()})
    }
    return parsed.get(file)
  }
  const found = new Map()
  const report = (file, path, message) => {
    const {document, lines} = load(file)
    const [start] = document.getIn(path, true)?.range ?? []
    const line = start === undefined ? undefined : lines.linePos(start).line
    found.set(`${file}\0${line}\0${message}`, {file, line, message})
  }
  // Each step another repository's action runs, into the local composite actions, with `rule`'s problems for it.
  // `gated` is whether an `if` around it, a job's, a step's or a composite action caller's, keeps it off pull requests.
  const steps = (file, base, list, where, seen, rule, gated = false) => {
    for (const [index, step] of (Array.isArray(list) ? list : []).entries()) {
      const local = typeof step?.uses === 'string' ? localPath(step.uses) : undefined
      const action = local === undefined ? undefined : actionFiles(local).find(candidate => load(candidate))
      const runs = action === undefined ? undefined : load(action).value?.runs
      const off = gated || offOnPullRequests(step?.if)
      if (typeof step?.uses !== 'string') continue
      else if (runs?.using === 'composite' && !seen.has(action)) {
        steps(action, ['runs', 'steps'], runs.steps, where, new Set([...seen, action]), rule, off)
      } else if (local === undefined) {
        for (const {input, message} of rule(actionName(step.uses), step.with ?? {}, off)) {
          const at = input === undefined ? [...base, index, 'uses'] : [...base, index, 'with', input]
          report(file, at, `${message}: ${where}`)
        }
      }
    }
  }
  const credentialed = (name, inputs) => violations(name, inputs)
  // `pullRequests` is whether a pull request runs these jobs: its workflow's own `on`, or its caller's.
  const jobs = (file, inherited, calls, pullRequests = runsOnPullRequests(load(file)?.value)) => {
    const workflow = load(file)?.value ?? {}
    for (const [id, job] of Object.entries(workflow.jobs ?? {})) {
      const reason = credentials(job ?? {}, workflow, inherited)
      if (reason !== undefined) {
        const where = `${file}'s ${id} job holds credentials (${reason}), so it restores no cache`
        steps(file, ['jobs', id, 'steps'], job.steps, where, new Set(), credentialed)
      }
      if (pullRequests) {
        const where = `${file}'s ${id} job runs on pull requests, which save no cache of their own`
        steps(file, ['jobs', id, 'steps'], job.steps, where, new Set(), pullRequestSaves, offOnPullRequests(job?.if))
      }
      // A reusable workflow's jobs get this job's permissions where they set none, and run on its pull requests.
      const called = typeof job?.uses === 'string' ? localPath(job.uses) : undefined
      if (called !== undefined && !calls.has(called)) {
        const {permissions} = permissionsOf(job, workflow, inherited)
        const onPullRequests = pullRequests && !offOnPullRequests(job?.if)
        jobs(called, {permissions, caller: `${file}'s ${id} job`}, new Set([...calls, called]), onPullRequests)
      }
    }
  }
  for (const file of workflows) {
    // A workflow only others call is checked through its callers, with their permissions.
    if (triggers(load(file)?.value).some(trigger => trigger !== 'workflow_call')) jobs(file, {}, new Set([file]))
  }
  return [...found.values()].toSorted((a, b) => a.file.localeCompare(b.file) || (a.line ?? 0) - (b.line ?? 0))
}

if (import.meta.main) {
  const root = fileURLToPath(new URL('../../', import.meta.url))
  const directory = '.github/workflows'
  const workflows = readdirSync(join(root, directory))
    .filter(name => /\.ya?ml$/u.test(name))
    .map(name => `${directory}/${name}`)
  const read = file => (existsSync(join(root, file)) ? readFileSync(join(root, file), 'utf8') : undefined)
  const problems = check(workflows, read)
  if (problems.length) {
    console.error(problems.map(({file, line, message}) => `${file}:${line}: ${message}`).join('\n'))
    throw new Error(
      'A job that holds credentials restores no cache, and a job a pull request runs saves none: remove the cache step, set the setup action’s caching off (or off on pull requests), or move what needs the credential into a job of its own (docs/maintainers/linting.md#workflows)',
    )
  }
  console.log(
    `Workflow caches: across ${workflows.length} workflows, no job that holds credentials restores a cache, and no job a pull request runs saves one`,
  )
}
