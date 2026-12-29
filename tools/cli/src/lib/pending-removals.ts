// Removals a release can't ship with still pending. A major release replaces the schema versions before it (decision
// 0093), so it can't ship while the removal ledger for that major (packages/schemas/removed-in-v<major>.json) still lists
// fields those schemas have yet to drop. A built-in name that moved to its ecosystem's registry stays for one minor
// release, deprecated (decision 0102), so no minor release after the one that shipped the deprecation can ship while the
// name's entry in packages/extractors/catalog/deprecated.json remains.
import {writeFileSync} from 'node:fs'
import {join} from 'node:path'
import {arrayOf, isString, optional, parseJson, shape} from './guards.ts'
import {jsonLines} from './json-lines.ts'
import type {VersionProblem} from './release.ts'
import {readText} from './repo.ts'

/** The first release major that replaces schema versions: 1.0.0 replaces the v0 schemas. */
const firstReplacingMajor = 1

const isLedger = shape({removals: arrayOf(shape({schema: isString, pointer: isString, replacement: isString}))})

/** The removal ledger a release of `major` must have emptied. */
export const removalLedger = (major: number) => `packages/schemas/removed-in-v${major}.json`

/** The ledger of deprecated built-in names, which the CLI also reads for each name's warning. */
export const deprecatedNames = 'packages/extractors/catalog/deprecated.json'

const isDeprecatedNames = shape({names: arrayOf(shape({name: isString, warning: isString, since: optional(isString)}))})

/** `version`'s major and minor (`[0, 15]` for `0.15.2-rc.1`), or undefined when it isn't a version. */
function minorOf(version: string): [number, number] | undefined {
  const match = /^(\d+)\.(\d+)\.\d+(?:-[0-9A-Za-z.-]+)?$/u.exec(version)
  return match ? [Number(match[1]), Number(match[2])] : undefined
}

/** Whether `version` is a later minor (or major) than `since`: a patch or prerelease of the same minor isn't. */
function laterMinor(version: string, since: string): boolean {
  const [next, shipped] = [minorOf(version), minorOf(since)]
  if (next === undefined || shipped === undefined) return false
  return next[0] > shipped[0] || (next[0] === shipped[0] && next[1] > shipped[1])
}

/**
 * The major `version` starts (`1` for `1.0.0` and `1.0.0-beta.1`), or undefined when it isn't a major's first release:
 * `1.1.0`, `1.0.1` and `2.3.4` start none.
 */
function startedMajor(version: string): number | undefined {
  const major = Number(/^(\d+)\.0\.0(?:-[0-9A-Za-z.-]+)?$/u.exec(version)?.[1])
  return Number.isInteger(major) ? major : undefined
}

/** Each schema field still pending in the ledger for the major `version` starts, as a problem at its entry. */
function pendingFields(root: string, version: string): VersionProblem[] {
  const major = startedMajor(version)
  if (major === undefined || major < firstReplacingMajor) return []
  const file = removalLedger(major)
  const text = readText(root, file)
  if (text === undefined) return []
  const {removals} = parseJson(text, isLedger, file)
  // Each entry's own line, by its place in the `removals` list, wherever that list sits in the file.
  const lines = jsonLines(text)
  return removals.map((entry, position) => {
    const line = lines.get(`/removals/${position}/pointer`)
    return {
      file,
      ...(line === undefined ? {} : {line}),
      message: `${version} is a major release, but ${entry.schema} still has ${entry.pointer || 'its root'} to remove (${entry.replacement}): ship that schema's next major without it and remove the entry first`,
    }
  })
}

/** Each deprecated built-in name a release of `version` must already have removed, as a problem at its entry. */
function dueNames(root: string, version: string): VersionProblem[] {
  const text = readText(root, deprecatedNames)
  if (text === undefined) return []
  const {names} = parseJson(text, isDeprecatedNames, deprecatedNames)
  const lines = jsonLines(text)
  return names.flatMap((entry, position) => {
    if (entry.since === undefined || !laterMinor(version, entry.since)) return []
    const line = lines.get(`/names/${position}/name`)
    return [
      {
        file: deprecatedNames,
        ...(line === undefined ? {} : {line}),
        message: `${entry.name} has been deprecated since ${entry.since}, so ${version} can't ship it: delete the built-in and what runs it only for that name, then its entry`,
      },
    ]
  })
}

/**
 * Checking a release `tag`, each deprecated name with no `since`, as a problem at its entry: a release tag's manifests
 * must have been bumped by `tools version`, which stamps it, or a later bump would take it for new and put its removal
 * off a release. None without a tag: in development an entry waits for the bump.
 */
export function unstampedNames(root: string, version: string, tag: string | undefined): VersionProblem[] {
  const text = tag === undefined ? undefined : readText(root, deprecatedNames)
  if (text === undefined) return []
  const {names} = parseJson(text, isDeprecatedNames, deprecatedNames)
  const lines = jsonLines(text)
  return names.flatMap((entry, position) => {
    if (entry.since !== undefined) return []
    const line = lines.get(`/names/${position}/name`)
    return [
      {
        file: deprecatedNames,
        ...(line === undefined ? {} : {line}),
        message: `${entry.name} has no \`since\`, so ${version} doesn't record that it ships the deprecation: bump with npm run tools -- version ${version}, which sets it`,
      },
    ]
  })
}

/** Each removal a release of `version` can't ship with still pending, as a problem at its ledger entry; none otherwise. */
export function pendingRemovals(root: string, version: string): VersionProblem[] {
  return [...pendingFields(root, version), ...dueNames(root, version)]
}

/**
 * Records `version` as the release that ships each deprecated name not yet shipped (`since`), so the next minor waits
 * on its removal. Returns the files it changed.
 */
export function stampDeprecations(root: string, version: string): string[] {
  const text = readText(root, deprecatedNames)
  if (text === undefined) return []
  const ledger = parseJson(text, isDeprecatedNames, deprecatedNames)
  const unshipped = ledger.names.filter(entry => entry.since === undefined)
  if (!unshipped.length) return []
  for (const entry of unshipped) entry.since = version
  writeFileSync(join(root, deprecatedNames), `${JSON.stringify(ledger, null, 2)}\n`)
  return [deprecatedNames]
}
