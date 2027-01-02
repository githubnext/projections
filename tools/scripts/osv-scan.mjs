// Checks the repository's locked dependencies (osv-lockfiles.mjs says which files) against OSV (https://osv.dev), which
// aggregates GitHub's advisories and RustSec's. The advisories .github/advisory-allowances.json accepts pass (decision
// 0227, docs/maintainers/dependency-advisories.md).
//
//   node tools/scripts/osv-scan.mjs                 every locked dependency: the scheduled scan; fails on an advisory
//   node tools/scripts/osv-scan.mjs --base <ref>    only the dependencies added, or moved to another version, since
//                                                   <ref>: a pull request's check, against its base
//   --warn                                          list what it finds, never fail, even when OSV can't be reached:
//                                                   release preparation, since the previous release's tag
//   --revisit <version>                             also list the allowances due by that Projections release
//   --json                                          print the findings as JSON instead of lines
//
// It needs network access to api.osv.dev and sends only package names and versions. It never calls npm's audit endpoint.
import {execFileSync} from 'node:child_process'
import {readFileSync} from 'node:fs'
import {parseArgs} from 'node:util'
import {fileURLToPath} from 'node:url'
import {changedPackages, distinctPackages, lockedPackages} from './osv-lockfiles.mjs'

const root = fileURLToPath(new URL('../../', import.meta.url))
const api = 'https://api.osv.dev/v1'
const batchSize = 1000
// How much of `git ls-files -z` to read: the file list of a large tree outgrows Node's 1 MiB default for execFileSync.
const maxFileListBytes = 64 * 1024 * 1024
// How much of one file `git show` may print: the root package-lock.json alone is several MiB.
const maxFileBytes = 256 * 1024 * 1024
export const allowancesFile = '.github/advisory-allowances.json'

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

/** The output of a git command run in the repository. */
const git = (args, maxBuffer = maxFileListBytes) => execFileSync('git', args, {cwd: root, encoding: 'utf8', maxBuffer})

/** The working tree's tracked files, and a reader that gives undefined for a file it doesn't track, such as a deleted lockfile. */
function workingTree() {
  const paths = git(['ls-files', '-z']).split('\0').filter(Boolean)
  const tracked = new Set(paths)
  return {paths, read: path => (tracked.has(path) ? readFileSync(`${root}${path}`, 'utf8') : undefined)}
}

/** A revision's files, and a reader that gives undefined for a file the revision lacks. */
function revision(ref) {
  const paths = git(['ls-tree', '-r', '-z', '--name-only', ref]).split('\0').filter(Boolean)
  const tracked = new Set(paths)
  return {paths, read: path => (tracked.has(path) ? git(['show', `${ref}:${path}`], maxFileBytes) : undefined)}
}

/**
 * The advisories OSV knows in these packages, each marked allowed or not. With `warnOnly`, a scan OSV can't answer
 * gives the reason instead, for the listing to report; otherwise it fails.
 */
async function scan(packages, allowed, warnOnly) {
  try {
    const findings = []
    for (const {ecosystem, name, version, ids} of await advisories(packages)) {
      for (const id of ids) findings.push({id, ecosystem, name, version, allowed: allowed.has(id), summary: await summary(id)})
    }
    return {findings}
  } catch (error) {
    if (!warnOnly) throw error
    return {findings: [], error: error instanceof Error ? error.message : String(error)}
  }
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
  const packages = base === undefined ? distinctPackages(locked) : changedSince(base, locked)
  const due = release === undefined ? [] : dueAllowances(allowancesText, release)
  const {findings, error} = await scan(packages, allowed, warnOnly)
  const blocking = findings.filter(finding => !finding.allowed)
  // An allowance no advisory matched in a full scan is left over from a fix that landed.
  const matched = new Set(findings.map(({id}) => id))
  const unused = base === undefined && error === undefined ? [...allowed.keys()].filter(id => !matched.has(id)) : []
  const scope = base === undefined ? `${packages.length} locked packages` : `${packages.length} packages added or changed since ${base}`
  if (json) {
    console.log(JSON.stringify({scope, base, checked: packages.length, findings, unused, due, error}, undefined, 2))
  } else {
    for (const {id, ecosystem, name, version, allowed: accepted, summary: text} of findings) {
      console.log(`${accepted ? 'allowed' : 'advisory'} ${id} ${ecosystem} ${name}@${version}: ${text}`)
    }
    for (const id of unused) console.log(`unused allowance ${id}: no locked package has it any more; remove it from ${allowancesFile}`)
    for (const {ids, revisit} of due) console.log(`due allowance ${ids.join(', ')}: to revisit by ${revisit}; see ${allowancesFile}`)
    if (error !== undefined) console.log(`osv: couldn't check ${scope}: ${error}`)
    else console.log(`osv: ${scope} checked, ${blocking.length} unallowed advisories`)
  }
  if (blocking.length && !warnOnly) process.exit(1)
}
