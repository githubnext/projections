import type {Entity} from '@githubnext/projections-schemas'
import type {EntityChange} from '@githubnext/projections-renderer-sdk/presentation'
import {fieldLines} from '@githubnext/projections-renderer-kit'
import {isRootEntity, isTransitiveSummary} from './kinds.js'
import {declaredRangeKey, shownVersionOf} from './versions.js'
import {rootChanges} from './project-data.js'
import {importNamesKey} from './import-names.js'
import {shortCommitLength} from '../constants.js'

/**
 * A package's fields that only restate its version when the version changes: where the new version was resolved from,
 * its integrity hash, and the Git revision, tag or ref it was pinned at. A version change is its card's detail
 * (`1.8.1 → 1.9.1`), so these would only repeat it.
 */
export const versionEchoes = ['version', declaredRangeKey, 'resolved', 'integrity', 'revision', 'tag', 'ref']

function shortCommit(value: string | undefined): string | undefined {
  if (value === undefined || !/^[0-9a-f]{40}(?:[0-9a-f]{24})?$/u.test(value)) return value
  return value.slice(0, shortCommitLength)
}

/**
 * Diff mode: what changed in a package, on its card, besides its version: a Git dependency's revision (abbreviated as
 * Git abbreviates it) when its card shows no new version, and whatever else changed alongside a version bump, such as a
 * Go `replace` directive dropped or a package now from another source. A workspace member or project says what changed
 * about it itself (`rootChanges`). A summary card has no fields: it says what it counts in its label, in words
 * (`8 → 10 more packages`), and its `count` is the fold's own bookkeeping, not a field of a package.
 */
export function packageFields(row: EntityChange<Entity>) {
  if (isTransitiveSummary(row.id)) return undefined
  const entity = row.after ?? row.before
  if (entity && isRootEntity(entity)) return rootChanges(row)
  const echoes = shownVersionOf(row.before) === shownVersionOf(row.after) ? ['version', declaredRangeKey] : versionEchoes
  // The names dependents import it under are its subtitle (`importNote`), not a field of its own.
  return fieldLines(row, {exclude: [...echoes, importNamesKey]}).map(line => ({
    ...line,
    before: shortCommit(line.before),
    after: shortCommit(line.after),
  }))
}
