import type {Entity} from '@githubnext/projections-schemas'
import type {EntityChange} from '@githubnext/projections-renderer-sdk/presentation'
import type {FieldLine} from '@githubnext/projections-renderer-kit'
import {versionOf} from './versions.js'
import {shortFingerprintLength} from '../constants.js'

/** An installed package's integrity (`data.integrity`): its hash's algorithm and a fingerprint of the hash. */
export interface PackageIntegrity {
  algorithm: string
  fingerprint: string
}

/** The word a card's integrity line starts with. */
export const integrityWord = 'integrity'

const isRecord = (value: unknown): value is Record<string, unknown> => typeof value === 'object' && value !== null && !Array.isArray(value)

/** A package's integrity (`data.integrity`), when it records one as `{algorithm, fingerprint}`. */
export function integrityOf(entity: Entity | undefined): PackageIntegrity | undefined {
  const integrity = entity?.data?.integrity
  if (!isRecord(integrity) || typeof integrity.algorithm !== 'string' || typeof integrity.fingerprint !== 'string') return undefined
  return {algorithm: integrity.algorithm, fingerprint: integrity.fingerprint}
}

/** An integrity as a card shows it: its algorithm and its fingerprint shortened as a commit is (`sha512 9956e573`). */
export function shortIntegrity(value: PackageIntegrity): string {
  return `${value.algorithm} ${value.fingerprint.slice(0, shortFingerprintLength)}`
}

/**
 * A package's integrity gained or lost at the same version: the lockfile now records a hash it didn't, or no longer
 * records one, as a line with the one fingerprint it has, shortened. Not a proven contents change (only one revision
 * has a hash to compare), so it isn't counted as one, but its card shows it and it is never folded away as churn.
 * Only for a package both revisions record the source of (`bothRecordSources`): another extractor's `integrity` is a
 * field like any other, and an extraction from before sources were recorded has none to have lost.
 */
export function integrityPresenceLine(row: EntityChange<Entity>): FieldLine | undefined {
  if (row.status !== 'modified') return undefined
  const version = versionOf(row.before)
  if (version === undefined || version !== versionOf(row.after)) return undefined
  const was = integrityOf(row.before),
    now = integrityOf(row.after)
  if ((was === undefined) === (now === undefined)) return undefined
  return {key: integrityWord, ...(was ? {before: shortIntegrity(was)} : {}), ...(now ? {after: shortIntegrity(now)} : {})}
}
