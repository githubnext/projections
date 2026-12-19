// The artifact the Action writes, as the CI artifact contract (artifact-contract.generated.mjs, from
// packages/schemas/src/artifact.ts) says: where each document goes, and whether what it is about to upload fits a
// profile, its own (`writer`) or a destination's. Nothing here restates a path or a limit.
import {readFileSync} from 'node:fs'
import {artifactContract} from './artifact-contract.generated.mjs'
import {builtinComparators} from './builtin-comparators.generated.mjs'

export const comparatorLayout = artifactContract.comparator
export const comparatorCopy = digest => `${comparatorLayout.prefix}${digest}${comparatorLayout.suffix}`
/** Where a version 3 artifact keeps each renderer file, by its kind (`document`, `notices`, ...) and SHA-256. */
export const rendererLayout = artifactContract.renderer
export const rendererCopy = (kind, digest) => `${rendererLayout.files[kind].prefix}${digest}${rendererLayout.files[kind].suffix}`

/** The custom comparator as named in a saved definition, excluding built-ins. */
export function comparatorFile(document) {
  const comparator = document?.provenance?.definition?.comparator
  if (typeof comparator === 'string') return builtinComparators.includes(comparator) ? undefined : comparator
  return typeof comparator?.file === 'string' ? comparator.file : undefined
}

/** The manifest's path at the artifact's root. */
export const artifactManifest = artifactContract.manifest
/** The manifest version the Action writes. */
export const artifactVersion = artifactContract.version
/** What every artifact the Action writes fits: everything the CLI imports. */
export const writerProfile = artifactContract.profiles.writer
/** What a projection ID in an artifact may be. */
export const projectionId = new RegExp(artifactContract.projectionId, 'u')

/** The roles of the documents an artifact holds for a projection. */
const roles = ['extraction', 'verification']
const kibibyte = 1024
const mebibyte = kibibyte * kibibyte

/** The path of projection `id`'s `role` document (`extraction` or `verification`) in the artifact the Action writes. */
export function artifactPath(id, role) {
  const {prefix, suffix} = artifactContract.layouts[artifactVersion][role]
  return `${prefix}${id}${suffix}`
}

/**
 * Adds `bytes` at `path` to an artifact's `files`, refusing a path another document already has, or one that differs
 * from another's only in case: downloaded to a case-insensitive file system (macOS's, Windows'), they are one file.
 */
export function place(files, path, bytes) {
  if (files.has(path)) throw new Error(`Two documents of this artifact would both be ${path}`)
  const folded = path.toLowerCase()
  const twin = [...files.keys()].find(other => other.toLowerCase() === folded)
  if (twin) {
    throw new Error(`${twin} and ${path} differ only in case, so a case-insensitive file system would keep one of them`)
  }
  files.set(path, bytes)
}

/** A byte count in the unit it is a whole number of: `8 MiB`, `256 KiB` or `1000 bytes`. */
function size(bytes) {
  if (bytes % mebibyte === 0) return `${bytes / mebibyte} MiB`
  if (bytes % kibibyte === 0) return `${bytes / kibibyte} KiB`
  return `${bytes} bytes`
}

/**
 * What in an artifact, its `manifest` and its `files` (path to bytes, the manifest's included), exceeds `profile`: a
 * sentence each, none when it fits.
 */
export function artifactProblems(manifest, files, profile) {
  const problems = []
  /** @param {string} what @param {number} actual @param {number} limit @param {(value: number) => string} [describe] */
  const over = (what, actual, limit, describe = String) => {
    if (actual > limit) problems.push(`${what} is ${describe(actual)}, more than ${describe(limit)}`)
  }
  over('The number of projections', manifest.projections.length, profile.projections)
  over('The number of files', files.size, profile.files)
  over(`The manifest, ${artifactManifest},`, files.get(artifactManifest)?.length ?? 0, profile.manifestBytes, size)
  for (const entry of manifest.comparators ?? []) {
    over(`The comparator ${entry.path}`, files.get(comparatorCopy(entry.sha256)).length, comparatorLayout.maxBytes, size)
  }
  for (const entry of manifest.renderers ?? []) {
    for (const kind of ['document', 'notices']) {
      if (entry[kind]) {
        const name = rendererCopy(kind, entry[kind].sha256)
        over(`The renderer ${entry.path}'s ${kind}, ${name},`, files.get(name).length, rendererLayout.files[kind].maxBytes, size)
      }
    }
  }
  for (const entry of manifest.projections) {
    const paths = {extraction: entry.path, verification: entry.verification?.path}
    for (const role of roles) {
      if (paths[role]) over(`The ${role} of ${entry.id}, ${paths[role]},`, files.get(paths[role]).length, profile.documentBytes[role], size)
    }
  }
  const total = [...files.values()].reduce((sum, bytes) => sum + bytes.length, 0)
  if (profile.totalBytes !== undefined) over('The total size of its files', total, profile.totalBytes, size)
  return problems
}

const positive = value => Number.isSafeInteger(value) && value > 0

/**
 * A destination's artifact profile (`artifact-profile`): the JSON file at `file`, the limits that destination accepts,
 * as `artifactProfiles` in packages/schemas/src/artifact.ts states them.
 */
export function readProfile(file) {
  let profile
  try {
    profile = JSON.parse(readFileSync(file, 'utf8'))
  } catch (error) {
    throw new Error(`The artifact profile ${file} couldn't be read: ${error instanceof Error ? error.message : error}`, {cause: error})
  }
  const valid =
    positive(profile?.projections) &&
    positive(profile.files) &&
    positive(profile.manifestBytes) &&
    roles.every(role => positive(profile.documentBytes?.[role])) &&
    (profile.totalBytes === undefined || positive(profile.totalBytes))
  if (!valid) {
    throw new Error(
      `The artifact profile ${file} must give positive whole numbers for projections, files, manifestBytes, documentBytes.extraction and documentBytes.verification, and optionally totalBytes`,
    )
  }
  return profile
}
