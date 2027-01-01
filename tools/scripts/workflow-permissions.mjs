// Reads a GitHub Actions workflow's top-level permissions and each job's own permissions block.
//
// It reads the subset of YAML that dist generates, line by line, so the release-config job that checks release.yml
// (release-permissions.mjs) needs no install. Within `jobs`, anything it doesn't recognize throws rather than being
// skipped, so a form it can't read fails the check instead of passing it.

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

const unquote = value => value.trim().replace(/^(["'])(.*)\1$/u, '$2')

/** Every scope at one level, for `read-all` and `write-all`. */
export const all = level => Object.fromEntries(scopes.map(scope => [scope, level]))

/** What follows a key's colon, without a trailing comment. */
const bare = rest => rest.replace(/(?:^|\s+)#.*$/u, '').trim()

/**
 * A mapping key line, quoted key or plain: its key, unquoted, and what follows the colon; undefined for any other. A
 * double-quoted key with an escape, which YAML would decode, and a merge key throw rather than being misread.
 */
const keyLine = line => {
  const match = /^ *("[^"]*"|'[^']*'|[^\s"'#:][^:#]*):(.*)$/u.exec(line)
  if (!match || /^\S/u.test(match[2])) return undefined
  else if (match[1].startsWith('"') && match[1].includes('\\')) throw new Error(`escaped key in "${line.trim()}"`)
  else if (unquote(match[1]) === '<<') throw new Error(`merge key in "${line.trim()}"`)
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
 * Within `jobs`, a job header or job key it can't read, or a first job or first job key at another indent, throws, so
 * unfamiliar syntax fails rather than being skipped.
 */
export const read = text => {
  const lines = text.split(/\r?\n/u)
  let top
  const jobs = {}
  let inJobs = false
  let job
  // The indent the next line must have: `jobs`' first job, or a job's first key. Deeper lines are nested only after it.
  let expected
  lines.forEach((line, index) => {
    const trimmed = line.trim()
    if (trimmed === '' || trimmed.startsWith('#')) return
    const indent = line.length - line.trimStart().length
    if (inJobs && expected !== undefined && indent !== indents.top && indent !== expected) {
      throw new Error(`"${trimmed}" is indented ${indent} spaces, not ${expected}`)
    }
    expected = undefined
    if (indent === indents.top) {
      const entry = keyLine(line)
      if (!entry) throw new Error(`unrecognized top-level line "${trimmed}"`)
      inJobs = entry.key === 'jobs'
      job = undefined
      if (entry.key === 'permissions') top = block(lines, index, indent, entry.rest)
      else if (inJobs && bare(entry.rest) !== '') throw new Error(`unrecognized jobs line "${trimmed}"`)
      else if (inJobs) expected = indents.job
    } else if (inJobs && indent <= indents.key) {
      const entry = keyLine(line)
      if (indent === indents.job && entry && bare(entry.rest) === '') {
        job = entry.key
        jobs[job] = undefined
        expected = indents.key
      } else if (indent === indents.key && entry && job !== undefined) {
        if (entry.key === 'permissions') jobs[job] = block(lines, index, indent, entry.rest)
      } else throw new Error(`unrecognized job line "${trimmed}"`)
    }
  })
  return {top, jobs}
}
