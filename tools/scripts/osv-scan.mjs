// Checks the repository's locked dependencies against OSV (https://osv.dev), which aggregates GitHub's advisories and
// RustSec's: the root package-lock.json (npm) and Cargo.lock (crates.io), and every tracked NuGet packages.lock.json,
// Go go.mod, Python requirements*.txt (exact pins only: a range names no one version), uv.lock and poetry.lock. Files
// under fixtures/ and testdata/ are test data and aren't scanned. The advisories .github/advisory-allowances.json accepts
// pass (decision 0123, docs/maintainers/dependency-advisories.md).
//
//   node tools/scripts/osv-scan.mjs                 every locked dependency: the scheduled scan; fails on an advisory
//   node tools/scripts/osv-scan.mjs --base <ref>    only the dependencies added, or moved to another version, since
//                                                   <ref>: a pull request's check, against its base
//   --warn                                          list what it finds, never fail: release preparation, since the
//                                                   previous release's tag
//   --revisit <version>                             also list the allowances due by that Projections release
//   --json                                          print the findings as JSON instead of lines
//
// It needs network access to api.osv.dev and sends only package names and versions. It never calls npm's audit endpoint.
import {execFileSync} from 'node:child_process'
import {readFileSync} from 'node:fs'
import {parseArgs} from 'node:util'
import {fileURLToPath} from 'node:url'

const root = fileURLToPath(new URL('../../', import.meta.url))
const api = 'https://api.osv.dev/v1'
const batchSize = 1000
// How much of `git ls-files -z` to read: the file list of a large tree outgrows Node's 1 MiB default for execFileSync.
const maxFileListBytes = 64 * 1024 * 1024
// How much of one file `git show` may print: the root package-lock.json alone is several MiB.
const maxFileBytes = 256 * 1024 * 1024
export const allowancesFile = '.github/advisory-allowances.json'

/** Registry packages in an npm v2/v3 lockfile; workspace links and the root aren't published packages. */
export function npmPackages(lock) {
  const found = new Map()
  for (const [key, entry] of Object.entries(lock.packages ?? {})) {
    if (!key.includes('node_modules/') || entry.link || !entry.version) continue
    const name = entry.name ?? key.slice(key.lastIndexOf('node_modules/') + 'node_modules/'.length)
    found.set(`${name}@${entry.version}`, {ecosystem: 'npm', name, version: entry.version})
  }
  return [...found.values()]
}

/** crates.io packages in a Cargo.lock; path and git dependencies have no registry source. */
export function cratePackages(text) {
  const found = []
  for (const block of text.split(/^\[\[package\]\]$/mu).slice(1)) {
    const field = name => new RegExp(`^${name} = "([^"]*)"$`, 'm').exec(block)?.[1]
    if (field('source')?.startsWith('registry+')) found.push({ecosystem: 'crates.io', name: field('name'), version: field('version')})
  }
  return found
}

/**
 * A crate vendored under packages/vendor, as the crates.io package it was copied from: its manifest's `[package]` name
 * and version. Cargo.lock records a vendored crate as a path dependency, with no registry source, so cratePackages
 * leaves it out.
 */
export function vendoredCrate(text) {
  const table = /^\[package\]$(?<body>[\s\S]*?)(?=^\[|(?![\s\S]))/mu.exec(text)?.groups?.body ?? ''
  const field = name => new RegExp(`^${name} = "([^"]*)"$`, 'm').exec(table)?.[1]
  const [name, version] = [field('name'), field('version')]
  return name && version ? [{ecosystem: 'crates.io', name, version}] : []
}

/** NuGet packages in a packages.lock.json, for every target framework; project references aren't published packages. */
export function nugetPackages(lock) {
  const found = []
  for (const framework of Object.values(lock.dependencies ?? {})) {
    for (const [name, entry] of Object.entries(framework)) {
      if (entry.type !== 'Project' && entry.resolved) found.push({ecosystem: 'NuGet', name, version: entry.resolved})
    }
  }
  return found
}

/** The lines of a go.mod directive, single or in a block, split into words, without comments. */
function goDirective(text, verb) {
  const lines = []
  let block = false
  for (const raw of text.split('\n')) {
    const words = raw
      .replace(/\/\/.*$/u, '')
      .trim()
      .split(/\s+/u)
      .filter(Boolean)
    if (block) {
      if (words.length === 1 && words[0] === ')') block = false
      else if (words.length) lines.push(words)
    } else if (words[0] === verb) {
      if (words.length === 2 && words[1] === '(') block = true
      else lines.push(words.slice(1))
    }
  }
  return lines
}

/**
 * Go modules a go.mod requires, which since Go 1.17 lists every module the build uses, after its replace directives: a
 * module replaced by a local directory isn't fetched. go.sum isn't read: it also holds modules only consulted for the
 * module graph, and older versions, which the build doesn't use.
 */
export function goPackages(text) {
  const replaced = new Map()
  for (const words of goDirective(text, 'replace')) {
    const arrow = words.indexOf('=>')
    const [from, fromVersion] = words.slice(0, arrow)
    const [to, toVersion] = words.slice(arrow + 1)
    replaced.set(fromVersion ? `${from}@${fromVersion}` : from, toVersion ? {name: to, version: toVersion} : undefined)
  }
  const found = []
  for (const [name, version] of goDirective(text, 'require')) {
    const key = replaced.has(`${name}@${version}`) ? `${name}@${version}` : name
    const target = replaced.has(key) ? replaced.get(key) : {name, version}
    if (target) found.push({ecosystem: 'Go', ...target})
  }
  return found
}

/** PyPI packages a requirements file pins exactly (`name==version`); a range names no one version to check. */
export function requirementsPackages(text) {
  const found = []
  // A backslash continues a line, as pip-compile writes each pin's --hash options.
  for (const raw of text.replaceAll(/\\\r?\n/gu, ' ').split('\n')) {
    const line = raw
      .replace(/(^|\s)#.*$/u, '')
      .replaceAll(/\s--hash[=\s]\S+/gu, '')
      .trim()
    const pin = /^([A-Za-z0-9][\w.-]*)(?:\[[^\]]*\])?\s*===?\s*([^\s,;]+)\s*(?:;.*)?$/u.exec(line)
    if (pin) found.push({ecosystem: 'PyPI', name: pin[1], version: pin[2]})
  }
  return found
}

/** PyPI packages in a uv.lock or poetry.lock; workspace members and path, Git and URL sources aren't from PyPI. */
export function pythonLockPackages(text) {
  const found = []
  for (const section of text.split(/^\[\[package\]\]$/mu).slice(1)) {
    const block = section.split(/^\[(?!package\.)/mu)[0]
    const field = name => new RegExp(`^${name} = "([^"]*)"$`, 'm').exec(block)?.[1]
    const uvSource = /^source = \{ ?(\w+)/mu.exec(block)?.[1]
    const fromIndex = uvSource ? uvSource === 'registry' : !/^\[package\.source\]$/mu.test(block)
    if (fromIndex && field('name') && field('version')) found.push({ecosystem: 'PyPI', name: field('name'), version: field('version')})
  }
  return found
}

/** The tracked dependency files beyond the root lockfiles, each with its reader; test data isn't scanned. */
export const readers = [
  {match: /(?:^|\/)packages\.lock\.json$/u, read: text => nugetPackages(JSON.parse(text))},
  {match: /(?:^|\/)go\.mod$/u, read: goPackages},
  {match: /(?:^|\/)requirements[^/]*\.txt$/u, read: requirementsPackages},
  {match: /(?:^|\/)(?:uv|poetry)\.lock$/u, read: pythonLockPackages},
  {match: /^packages\/vendor\/[^/]+\/Cargo\.toml$/u, read: vendoredCrate},
]
const testData = /(?:^|\/)(?:fixtures|testdata)\//u
/** The root lockfiles, always read: npm's and Cargo's. */
const rootLockfiles = [
  {path: 'package-lock.json', read: text => npmPackages(JSON.parse(text))},
  {path: 'Cargo.lock', read: cratePackages},
]

/** Which of these repository paths are scanned, each with its reader. */
export function scanned(paths) {
  return paths.flatMap(path => {
    const reader = testData.test(path) ? undefined : readers.find(({match}) => match.test(path))
    return reader ? [{path, read: reader.read}] : []
  })
}

async function post(path, body) {
  const response = await fetch(`${api}${path}`, {method: 'POST', headers: {'content-type': 'application/json'}, body: JSON.stringify(body)})
  if (!response.ok) throw new Error(`OSV ${path} answered ${response.status}: ${await response.text()}`)
  return response.json()
}

/** Advisory IDs per package; follows OSV's pagination for packages with many advisories. */
async function advisories(packages) {
  const results = []
  for (let start = 0; start < packages.length; start += batchSize) {
    const slice = packages.slice(start, start + batchSize)
    const queries = slice.map(({ecosystem, name, version}) => ({package: {ecosystem, name}, version}))
    const {results: batch} = await post('/querybatch', {queries})
    for (const [index, result] of batch.entries()) {
      const ids = (result.vulns ?? []).map(vuln => vuln.id)
      let token = result.next_page_token
      while (token) {
        const page = await post('/query', {...queries[index], page_token: token})
        ids.push(...(page.vulns ?? []).map(vuln => vuln.id))
        token = page.next_page_token
      }
      if (ids.length) results.push({...slice[index], ids})
    }
  }
  return results
}

async function summary(id) {
  const response = await fetch(`${api}/vulns/${encodeURIComponent(id)}`)
  if (!response.ok) return ''
  const vuln = await response.json()
  return vuln.summary ?? vuln.details?.split('\n')[0] ?? ''
}

/** Each allowed advisory ID, with the allowance that accepts it, from the allowances file's text. */
export function allowedAdvisories(text) {
  const allowed = new Map()
  for (const allowance of JSON.parse(text).allowances ?? []) {
    for (const id of allowance.ids) allowed.set(id, allowance)
  }
  return allowed
}

/** The allowances to revisit by this release: those whose `revisit` is this version or an earlier one. */
export function dueAllowances(text, version) {
  // A prerelease counts as the release it leads to; numeric collation orders 0.15.10 after 0.15.9.
  const release = version.split(/[-+]/u)[0]
  return (JSON.parse(text).allowances ?? []).filter(({revisit}) => revisit.localeCompare(release, 'en', {numeric: true}) <= 0)
}

/** A package's identity across ecosystems and versions. */
const packageKey = ({ecosystem, name, version}) => `${ecosystem} ${name}@${version}`

/**
 * The locked packages one revision holds: its root lockfiles and every scanned file among `paths`, read by `read`
 * (which gives undefined for a file the revision lacks), without duplicates.
 */
export function lockedPackages(paths, read) {
  const files = [...rootLockfiles, ...scanned(paths)]
  const found = files.flatMap(({path, read: parse}) => {
    const text = read(path)
    return text === undefined ? [] : parse(text)
  })
  return [...new Map(found.map(item => [packageKey(item), item])).values()]
}

/** The packages `after` locks that `before` didn't: each added dependency, and each moved to another version. */
export function changedPackages(before, after) {
  const known = new Set(before.map(packageKey))
  return after.filter(item => !known.has(packageKey(item)))
}

/** The output of a git command run in the repository. */
const git = (args, maxBuffer = maxFileListBytes) => execFileSync('git', args, {cwd: root, encoding: 'utf8', maxBuffer})

/** The working tree's tracked files, and a reader of them. */
function workingTree() {
  return {paths: git(['ls-files', '-z']).split('\0').filter(Boolean), read: path => readFileSync(`${root}${path}`, 'utf8')}
}

/** A revision's files, and a reader that gives undefined for a file the revision lacks. */
function revision(ref) {
  const paths = git(['ls-tree', '-r', '-z', '--name-only', ref]).split('\0').filter(Boolean)
  const tracked = new Set(paths)
  return {paths, read: path => (tracked.has(path) ? git(['show', `${ref}:${path}`], maxFileBytes) : undefined)}
}

/** Of the packages locked now, those added or moved to another version since a revision. */
function changedSince(ref, locked) {
  const before = revision(ref)
  return changedPackages(lockedPackages(before.paths, before.read), locked)
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const {values} = parseArgs({
    options: {base: {type: 'string'}, revisit: {type: 'string'}, warn: {type: 'boolean'}, json: {type: 'boolean'}},
  })
  const {base, revisit: release, warn: warnOnly, json} = values
  const allowancesText = readFileSync(`${root}${allowancesFile}`, 'utf8')
  const allowed = allowedAdvisories(allowancesText)
  const head = workingTree()
  const locked = lockedPackages(head.paths, head.read)
  const packages = base === undefined ? locked : changedSince(base, locked)
  const findings = []
  for (const {ecosystem, name, version, ids} of await advisories(packages)) {
    for (const id of ids) findings.push({id, ecosystem, name, version, allowed: allowed.has(id), summary: await summary(id)})
  }
  const blocking = findings.filter(finding => !finding.allowed)
  // An allowance no advisory matched in a full scan is left over from a fix that landed.
  const matched = new Set(findings.map(({id}) => id))
  const unused = base === undefined ? [...allowed.keys()].filter(id => !matched.has(id)) : []
  const due = release === undefined ? [] : dueAllowances(allowancesText, release)
  const scope = base === undefined ? `${packages.length} locked packages` : `${packages.length} packages added or changed since ${base}`
  if (json) {
    console.log(JSON.stringify({scope, base, checked: packages.length, findings, unused, due}, undefined, 2))
  } else {
    for (const {id, ecosystem, name, version, allowed: accepted, summary: text} of findings) {
      console.log(`${accepted ? 'allowed' : 'advisory'} ${id} ${ecosystem} ${name}@${version}: ${text}`)
    }
    for (const id of unused) console.log(`unused allowance ${id}: no locked package has it any more; remove it from ${allowancesFile}`)
    for (const {ids, revisit} of due) console.log(`due allowance ${ids.join(', ')}: to revisit by ${revisit}; see ${allowancesFile}`)
    console.log(`osv: ${scope} checked, ${blocking.length} unallowed advisories`)
  }
  if (blocking.length && !warnOnly) process.exit(1)
}
