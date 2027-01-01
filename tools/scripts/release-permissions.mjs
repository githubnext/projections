// Fails if a job dist owns in .github/workflows/release.yml gets a wider GITHUB_TOKEN than it has today.
//
//   node tools/scripts/release-permissions.mjs   check .github/workflows/release.yml
//
// build-local-artifacts runs cargo, build scripts and npm builds with GH_TOKEN in its environment, so its token must
// stay read-only. dist gives it its own permissions block, with `contents: read`, only because
// `github-attestations = true` in dist-workspace.toml (with `github-attestations-phase` at its default,
// build-local-artifacts) makes it the job that attests the archives; otherwise it inherits release.yml's top-level
// `contents: write`. dist ignores [dist.github-custom-job-permissions]
// for its own jobs, so this check is what keeps the block there. The other jobs dist owns inherit the top-level
// permissions today; the check keeps them from growing.
//
// release.yml is generated YAML, read line by line so the release-config job needs no install. Anything it doesn't
// recognize fails.
import {readFile} from 'node:fs/promises'
import path from 'node:path'
import {fileURLToPath} from 'node:url'

const defaultRoot = fileURLToPath(new URL('../../', import.meta.url))
export const workflow = '.github/workflows/release.yml'

/** What each level of access allows, in order: a job may have a scope at its ceiling's level or below. */
const levels = ['none', 'read', 'write']
/** Every scope a GITHUB_TOKEN can have, for `read-all` and `write-all`. */
const scopes = [
  'actions',
  'attestations',
  'checks',
  'contents',
  'deployments',
  'discussions',
  'id-token',
  'issues',
  'models',
  'packages',
  'pages',
  'pull-requests',
  'repository-projects',
  'security-events',
  'statuses',
]

/**
 * The widest token each dist-owned job may get. `own` means the job must declare its own permissions block rather
 * than inherit release.yml's top-level one.
 */
export const ceilings = {
  'build-local-artifacts': {own: true, scopes: {attestations: 'write', contents: 'read', 'id-token': 'write'}},
  plan: {own: false, scopes: {contents: 'write'}},
  'build-global-artifacts': {own: false, scopes: {contents: 'write'}},
  host: {own: false, scopes: {contents: 'write'}},
  announce: {own: false, scopes: {contents: 'write'}},
}

const unquote = value => value.trim().replace(/^(["'])(.*)\1$/u, '$2')

/** Every scope at one level, for `read-all` and `write-all`. */
const all = level => Object.fromEntries(scopes.map(scope => [scope, level]))

/** What follows a key's colon, without a trailing comment. */
const bare = rest => rest.replace(/(?:^|\s+)#.*$/u, '').trim()

/** A mapping key line, quoted key or plain: its key, unquoted, and what follows the colon; undefined for any other. */
const keyLine = line => {
  const match = /^ *("[^"]*"|'[^']*'|[^\s"'#:][^:#]*):(.*)$/u.exec(line)
  if (!match || /^\S/u.test(match[2])) return undefined
  else return {key: unquote(match[1]), rest: match[2]}
}

/** A permissions value written on the `permissions:` line itself, or undefined when the block follows. */
const inline = value => {
  const text = bare(value)
  if (text === '') return undefined
  else if (text === '{}') return {}
  else if (unquote(text) === 'read-all') return all('read')
  else if (unquote(text) === 'write-all') return all('write')
  else if (text.startsWith('{') && text.endsWith('}')) {
    return Object.fromEntries(
      text
        .slice(1, -1)
        .split(',')
        .map(entry => {
          const [scope, level, ...rest] = entry.split(':')
          if (level === undefined || rest.length > 0) throw new Error(`unrecognized permission "${entry.trim()}"`)
          return [unquote(scope), unquote(level)]
        }),
    )
  } else throw new Error(`unrecognized permissions "${text}"`)
}

/** The permissions block whose `permissions:` line is `lines[start]`, indented `indent` spaces, with `rest` after it. */
const block = (lines, start, indent, rest) => {
  const value = inline(rest)
  if (value) return value
  const permissions = {}
  for (const line of lines.slice(start + 1)) {
    if (line.trim() === '' || line.trim().startsWith('#')) continue
    const depth = line.length - line.trimStart().length
    if (depth <= indent) break
    const match = /^\s*("[^"]+"|'[^']+'|[\w-]+)\s*:\s*("[^"]*"|'[^']*'|[\w-]+)\s*(?:#.*)?$/u.exec(line)
    if (!match) throw new Error(`unrecognized permission line "${line.trim()}"`)
    permissions[unquote(match[1])] = unquote(match[2])
  }
  return permissions
}

/** How many spaces a line is indented: a workflow's top-level keys, its jobs and each job's keys. */
const indents = {top: 0, job: 2, key: 4}

/**
 * The top-level permissions and each job's own permissions block (undefined when it has none) in a workflow's text.
 * Within `jobs`, a job header or job key it can't read throws, so unfamiliar syntax fails rather than being skipped.
 */
export const read = text => {
  const lines = text.split(/\r?\n/u)
  let top
  const jobs = {}
  let inJobs = false
  let job
  lines.forEach((line, index) => {
    const trimmed = line.trim()
    if (trimmed === '' || trimmed.startsWith('#')) return
    const indent = line.length - line.trimStart().length
    const entry = keyLine(line)
    if (indent === indents.top) {
      if (!entry) throw new Error(`unrecognized top-level line "${trimmed}"`)
      inJobs = entry.key === 'jobs'
      job = undefined
      if (entry.key === 'permissions') top = block(lines, index, indent, entry.rest)
      else if (inJobs && bare(entry.rest) !== '') throw new Error(`unrecognized jobs line "${trimmed}"`)
    } else if (inJobs && indent <= indents.key) {
      if (indent === indents.job && entry && bare(entry.rest) === '') {
        job = entry.key
        jobs[job] = undefined
      } else if (indent === indents.key && entry && job !== undefined) {
        if (entry.key === 'permissions') jobs[job] = block(lines, index, indent, entry.rest)
      } else throw new Error(`unrecognized job line "${trimmed}"`)
    }
  })
  return {top, jobs}
}

/** The problems with a release workflow's permissions: empty when every dist-owned job is within its ceiling. */
export const problems = text => {
  const {top, jobs} = read(text)
  const found = []
  for (const [name, ceiling] of Object.entries(ceilings)) {
    if (!(name in jobs)) {
      found.push(`${name}: no such job; if dist renamed it, update the ceilings in tools/scripts/release-permissions.mjs`)
      continue
    }
    const own = jobs[name]
    if (ceiling.own && !own) {
      found.push(
        `${name}: no permissions block, so it inherits release.yml's top-level token; dist writes its read-only block only while dist-workspace.toml has github-attestations = true and leaves github-attestations-phase at build-local-artifacts`,
      )
      continue
    }
    // With no block anywhere, the token is the repository's default, which may be write-all.
    const effective = own ?? top ?? all('write')
    if (ceiling.own && effective.contents !== 'read') {
      found.push(`${name}: contents is ${effective.contents ?? 'none'}, not read`)
    }
    for (const [scope, level] of Object.entries(effective)) {
      if (!levels.includes(level)) found.push(`${name}: ${scope} has unrecognized level "${level}"`)
      else if (levels.indexOf(level) > levels.indexOf(ceiling.scopes[scope] ?? 'none')) {
        const from = own ? 'its own block' : "release.yml's top-level permissions"
        found.push(`${name}: ${scope}: ${level} (from ${from}) is wider than ${ceiling.scopes[scope] ?? 'none'}`)
      }
    }
  }
  return found
}

/** Checks the release workflow at `root`, writing its problems to stderr; false when it has any. */
export const check = async (root = defaultRoot) => {
  const found = problems(await readFile(path.join(root, workflow), 'utf8'))
  if (found.length > 0) {
    process.stderr.write(`${workflow} gives dist's jobs wider tokens than allowed:\n${found.map(problem => `  ${problem}\n`).join('')}`)
  }
  return found.length === 0
}

if (import.meta.main && !(await check())) process.exitCode = 1
