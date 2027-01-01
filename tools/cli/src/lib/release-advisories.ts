// Release preparation's advisory listing (decision 0227, docs/maintainers/dependency-advisories.md): the advisories OSV
// knows in the dependencies a release adds, or moves to another version, since the previous release's tag, and the
// accepted advisories (.github/advisory-allowances.json) due to be revisited by it. It's for the maintainer to weigh:
// nothing in it fails the release. tools/scripts/osv-scan.mjs makes it.
import {execFileSync, spawnSync} from 'node:child_process'
import {join} from 'node:path'
import {advisoryListingBytes, advisoryListingTimeoutMs} from '../constants.ts'
import {arrayOf, errorMessage, isBoolean, isString, optional, parseJson, shape} from './guards.ts'

/** An advisory in a dependency the release adds or changes. */
export interface AdvisoryFinding {
  id: string
  ecosystem: string
  name: string
  version: string
  /** Whether .github/advisory-allowances.json accepts it. */
  allowed: boolean
  summary: string
}

/** An accepted advisory whose `revisit` release is this one or earlier. */
export interface DueAllowance {
  ids: string[]
  revisit: string
  reason: string
  exit: string
}

export interface AdvisoryListing {
  /** The previous release's tag the dependencies are compared with. */
  since: string
  findings: AdvisoryFinding[]
  due: DueAllowance[]
  /** Why there are no findings (OSV unreachable, say): the due allowances, read locally, are still listed. It never stops the bump. */
  error?: string
}

/** Lists a release's advisories, or gives undefined when there is no previous release to compare with. */
export type AdvisoryLister = (root: string, version: string) => AdvisoryListing | undefined

/** The newest release tag HEAD descends from, or undefined before the first release (git describe finds none). */
function previousReleaseTag(root: string): string | undefined {
  const described = spawnSync('git', ['describe', '--tags', '--abbrev=0', '--match', 'v[0-9]*.[0-9]*.[0-9]*'], {
    cwd: root,
    encoding: 'utf8',
  })
  return described.status === 0 ? described.stdout.trim() : undefined
}

/** What the OSV scan prints with --json, as far as the listing reads it. */
const scanOutput = shape({
  findings: arrayOf(shape({id: isString, ecosystem: isString, name: isString, version: isString, allowed: isBoolean, summary: isString})),
  due: arrayOf(shape({ids: arrayOf(isString), revisit: isString, reason: arrayOf(isString), exit: isString})),
  error: optional(isString),
})

/** Runs the OSV scan of what changed since the previous release's tag, listing rather than failing. */
export const listReleaseAdvisories: AdvisoryLister = (root, version) => {
  const since = previousReleaseTag(root)
  if (since === undefined) return undefined
  try {
    const output = execFileSync(
      process.execPath,
      [join(root, 'tools/scripts/osv-scan.mjs'), '--base', since, '--warn', '--json', '--revisit', version],
      {cwd: root, encoding: 'utf8', maxBuffer: advisoryListingBytes, timeout: advisoryListingTimeoutMs, stdio: ['ignore', 'pipe', 'pipe']},
    )
    const {findings, due, error} = parseJson(output, scanOutput, 'the OSV scan')
    const listing = {since, findings, due: due.map(allowance => ({...allowance, reason: allowance.reason.join(' ')}))}
    return error === undefined ? listing : {...listing, error}
  } catch (error) {
    // The listing is advice: a scan that can't run (OSV unreachable, say) is reported in it, never fails the bump.
    return {since, findings: [], due: [], error: errorMessage(error).split('\n')[0] ?? ''}
  }
}

/** The line `tools version` adds to what to do next when the listing has something to weigh, or undefined. */
export function advisoryNote(listing: AdvisoryListing | undefined): string | undefined {
  if (listing === undefined) return undefined
  if (listing.error !== undefined) {
    return `# Couldn't list advisories since ${listing.since} (${listing.error}), and ${listing.due.length} allowances are due to revisit: run node tools/scripts/osv-scan.mjs --base ${listing.since} --warn before tagging`
  }
  const open = listing.findings.filter(finding => !finding.allowed).length
  if (open === 0 && listing.due.length === 0) return undefined
  return `# Weigh before tagging (they don't fail the release; docs/maintainers/dependency-advisories.md): ${open} unallowed advisories in dependencies changed since ${listing.since}, ${listing.due.length} allowances due to revisit`
}
