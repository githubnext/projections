import type {Entity} from '@githubnext/projections-schemas'
import type {EntityChange} from '@githubnext/projections-renderer-sdk/presentation'
import type {ComparisonModel, FieldLine, StatusPart} from '@githubnext/projections-renderer-kit'
import {versionOf} from './versions.js'

/**
 * An installed package's source as workspace-dependencies records it (`data.source`): how it was fetched (`registry`,
 * `git`, `tarball`, `file` or `link`) and, where known, the origin it came from (`https://registry.npmjs.org`).
 */
export interface PackageSource {
  kind: string
  host?: string
}

/** An installed package's integrity (`data.integrity`): its hash's algorithm and a fingerprint of the hash. */
interface PackageIntegrity {
  algorithm: string
  fingerprint: string
}

const isRecord = (value: unknown): value is Record<string, unknown> => typeof value === 'object' && value !== null && !Array.isArray(value)

/** A package's source (`data.source`), when it records one as `{kind, host?}`. */
export function sourceOf(entity: Entity | undefined): PackageSource | undefined {
  const source = entity?.data?.source
  if (!isRecord(source) || typeof source.kind !== 'string') return undefined
  return typeof source.host === 'string' ? {kind: source.kind, host: source.host} : {kind: source.kind}
}

function integrityOf(entity: Entity | undefined): PackageIntegrity | undefined {
  const integrity = entity?.data?.integrity
  if (!isRecord(integrity) || typeof integrity.algorithm !== 'string' || typeof integrity.fingerprint !== 'string') return undefined
  return {algorithm: integrity.algorithm, fingerprint: integrity.fingerprint}
}

/**
 * How a package's source changed: `host`, fetched from another server with the same kind of source; `kind`, fetched
 * another way (a registry package now from Git, a tarball or a file); `contents`, the same version from the same
 * source with another integrity hash.
 */
export type SourceChangeKind = 'host' | 'kind' | 'contents'

/** A package's source change, and the host it now comes from when no package of the base revision came from it. */
export interface SourceChange {
  change: SourceChangeKind
  before: PackageSource
  after: PackageSource
  newHost?: string
}

/** Every host a revision's packages came from. */
export function sourceHosts(model: ComparisonModel, side: 'before' | 'after'): ReadonlySet<string> {
  const hosts = new Set<string>()
  for (const row of model.entities) {
    const host = sourceOf(row[side])?.host
    if (host !== undefined) hosts.add(host)
  }
  return hosts
}

/**
 * A modified package's source change, if its source changed (see `SourceChangeKind`), with `newHost` when the host it
 * now comes from is none of `baseHosts`, the hosts of the base revision's packages. Nothing when either revision
 * doesn't record a source, as an extraction from before sources were recorded doesn't; and a change of contents only
 * at the same version, under the same algorithm, since a new version always has new contents and a new algorithm
 * (another package manager) hashes the same contents differently.
 */
export function sourceChange(row: EntityChange<Entity>, baseHosts?: ReadonlySet<string>): SourceChange | undefined {
  if (row.status !== 'modified') return undefined
  const before = sourceOf(row.before),
    after = sourceOf(row.after)
  if (!before || !after) return undefined
  const newHost = after.host !== undefined && baseHosts !== undefined && !baseHosts.has(after.host) ? {newHost: after.host} : {}
  if (before.kind !== after.kind) return {change: 'kind', before, after, ...newHost}
  if (before.host !== undefined && after.host !== undefined && before.host !== after.host) {
    return {change: 'host', before, after, ...newHost}
  }
  const version = versionOf(row.before)
  if (version === undefined || version !== versionOf(row.after)) return undefined
  const old = integrityOf(row.before),
    current = integrityOf(row.after)
  if (!old || !current) return undefined
  if (old.algorithm !== current.algorithm || old.fingerprint === current.fingerprint) return undefined
  return {change: 'contents', before, after}
}

/** Each kind of source as a card says it. */
const sourceKindWords: Readonly<Record<string, string>> = {
  registry: 'registry',
  git: 'Git',
  tarball: 'tarball',
  file: 'file',
  link: 'link',
}

/** The words a card's status says for each source change, and for one to a host the base revision never used. */
const sourceStatusWords: Readonly<Record<SourceChangeKind | 'newHost', string>> = {
  host: 'Source changed',
  kind: 'Source changed',
  contents: 'Contents changed',
  newHost: 'New source host',
}

/** The words of a source change's lines on its card. */
const sourceLineWords = {
  changed: 'Source changed',
  contents: 'Same version, different contents',
  newHost: 'Host new to this workspace',
} as const

/** The scheme a host is shown without: the one nearly every registry uses. */
const quietScheme = 'https://'

/** A host as a card shows it: without `https://` (`registry.npmjs.org`), with any other scheme (`ssh://github.com`). */
export function hostText(host: string): string {
  return host.startsWith(quietScheme) ? host.slice(quietScheme.length) : host
}

/**
 * A source as a card shows it: a registry by its host (`registry.npmjs.org`), any other kind by its word and its host
 * where it has one (`Git · github.com`, `file`).
 */
export function sourceText(source: PackageSource): string {
  const kind = sourceKindWords[source.kind] ?? source.kind
  if (source.host === undefined) return kind
  return source.kind === 'registry' ? hostText(source.host) : `${kind} · ${hostText(source.host)}`
}

/**
 * A source change as its card's status part: `Source changed`, `Contents changed` or, for a host the base revision
 * never used, `New source host`, with the warning icon, so it reads apart from a version change beside it.
 */
export function sourceStatus(change: SourceChange): StatusPart {
  return {
    status: 'modified',
    glyph: '!',
    icon: 'warning',
    label: sourceStatusWords[change.newHost === undefined ? change.change : 'newHost'],
  }
}

/**
 * A source change as lines on its card, first among its changes: `Source changed registry.npmjs.org →
 * npm.example.net` (a line of words, the values as written), and `Host new to this workspace` for a host
 * the base revision never used; or `Same version, different contents`.
 */
export function sourceLines(change: SourceChange): FieldLine[] {
  if (change.change === 'contents') return [{key: sourceLineWords.contents, summary: true}]
  const moved: FieldLine = {key: sourceLineWords.changed, prose: true, before: sourceText(change.before), after: sourceText(change.after)}
  return change.newHost === undefined ? [moved] : [moved, {key: sourceLineWords.newHost, summary: true}]
}
