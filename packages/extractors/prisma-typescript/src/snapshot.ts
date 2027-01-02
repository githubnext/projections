// A pre-exported schema (`inputs.snapshot`): a `database/v0` extraction the project's own tooling wrote, read as it is,
// in place of reading Prisma's schema or contract. prisma-schema reads it the same way.
import type {Extraction} from '@githubnext/projections-sdk/schemas'
import {MAX_SNAPSHOT_BYTES} from './constants.ts'
import {revisionText, type ReadRevision} from './revision.ts'

/** The authority a snapshot's extraction names, as prisma-schema's does. */
export const SNAPSHOT_AUTHORITY = 'pre-exported database schema'

/** The schema a snapshot must be. */
const SNAPSHOT_SCHEMA = 'database/v0'

/** The extractions `readSnapshot` read, as a writer wrote them: exact numbers and escaped keys included. */
const preExported = new WeakSet<object>()

/**
 * Whether `extraction` is a pre-exported schema `readSnapshot` read: one already in the form a writer writes (its
 * exact numbers and escaped keys as written), which an extractor process writes to stdout as it is, never through the
 * SDK's writer again.
 */
export function isPreExported(extraction: object): boolean {
  return preExported.has(extraction)
}

/** What a snapshot is read from: the examined revision. */
export interface SnapshotRequest {
  readonly root: string
  readonly files: readonly string[]
  /** Reads a file of the revision: the SDK request's reader (`revisionReader`); absent, files are read under `root`. */
  readonly read?: ReadRevision | undefined
}

type Json = null | boolean | number | string | Json[] | {[key: string]: Json}

const isObject = (value: unknown): value is Record<string, Json> => typeof value === 'object' && value !== null && !Array.isArray(value)

/** A repository-relative path, `/`-separated, that stays within the repository. */
function inside(relative: string): string {
  const segments = relative
    .replaceAll('\\', '/')
    .split('/')
    .filter(segment => segment !== '' && segment !== '.')
  if (relative.startsWith('/') || /^[A-Za-z]:/u.test(relative) || segments.includes('..') || relative.includes('\0')) {
    throw new Error(`inputs.snapshot must stay within the repository: ${relative}`)
  }
  return segments.join('/')
}

/** Why `value` isn't a `database/v0` extraction, as prisma-schema checks a snapshot; `undefined` when it is one. */
function problem(value: unknown): string | undefined {
  if (!isObject(value) || value.protocolVersion !== 0 || value.schema !== SNAPSHOT_SCHEMA) {
    return `Exported extraction must have protocolVersion 0, schema ${SNAPSHOT_SCHEMA}, entities and relationships`
  }
  const {entities, relationships, metadata} = value
  if (!Array.isArray(entities) || !Array.isArray(relationships)) {
    return `Exported extraction must have protocolVersion 0, schema ${SNAPSHOT_SCHEMA}, entities and relationships`
  }
  for (const item of [...entities, ...relationships]) {
    if (!isObject(item)) return 'Exported item must be an object'
    if (typeof item.id !== 'string' || typeof item.kind !== 'string') return 'Exported item requires id and kind'
    if (item.data !== undefined && !isObject(item.data)) return 'Exported item data must be an object'
    if (item.kind === 'column' && (!isObject(item.data) || typeof item.data.type !== 'string' || !item.data.type)) {
      return `Database column ${item.id} data.type must be a nonempty string`
    }
  }
  if (metadata !== undefined && !isObject(metadata)) return 'Schema metadata must be an object'
  return undefined
}

/**
 * The pre-exported schema `snapshot` names, read as it is: its authority `pre-exported database schema` and its
 * `metadata.snapshot` the file. A revision without it (one from before it was added) is absent, the snapshot its
 * missing input. One that isn't a `database/v0` extraction fails, saying what is wrong.
 */
export function readSnapshot(request: SnapshotRequest, snapshot: string): Extraction {
  const relative = inside(snapshot)
  const metadata = {authority: SNAPSHOT_AUTHORITY, snapshot}
  if (!request.files.includes(relative)) {
    const absent: Extraction = {
      protocolVersion: 0,
      schema: SNAPSHOT_SCHEMA,
      presence: 'absent',
      missingInputs: [snapshot],
      entities: [],
      relationships: [],
      metadata,
    }
    preExported.add(absent)
    return absent
  }
  let text: string
  try {
    text = revisionText(request.root, relative, MAX_SNAPSHOT_BYTES, request.read)
  } catch (error) {
    throw new Error(`The snapshot inputs.snapshot names, ${snapshot}, must be a regular file of at most ${MAX_SNAPSHOT_BYTES} bytes`, {
      cause: error,
    })
  }
  let value: unknown
  try {
    // A byte order mark before the JSON, which some tools write, is no part of it.
    value = JSON.parse(text.replace(/^\uFEFF/u, ''))
  } catch (error) {
    throw new Error(`The snapshot inputs.snapshot names, ${snapshot}, isn't JSON: export it again`, {cause: error})
  }
  const wrong = problem(value)
  if (wrong !== undefined || !isObject(value)) {
    throw new Error(`The snapshot inputs.snapshot names, ${snapshot}, isn't a database extraction: export it again. ${wrong ?? ''}`.trim())
  }
  const given = isObject(value.metadata) ? value.metadata : {}
  // eslint-disable-next-line @typescript-eslint/no-unsafe-type-assertion -- `problem` checked it is a database/v0 extraction.
  const read = {...value, metadata: {...given, ...metadata}} as unknown as Extraction
  preExported.add(read)
  return read
}

/**
 * Write `extraction` to stdout as the extractor process's result: a pre-exported schema as it was written (passing it
 * through the SDK's writer again would escape its exact numbers as objects), any other with the SDK's `result`.
 */
export function publish(extraction: Extraction, write: (fields: Omit<Extraction, 'protocolVersion'>) => unknown): void {
  if (isPreExported(extraction)) {
    process.stdout.write(JSON.stringify(extraction))
    return
  }
  // The CLIs released before protocolVersion was a field result() takes reject it, so it's left to result().
  const {protocolVersion: _version, ...fields} = extraction
  write(fields)
}
