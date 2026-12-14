import type {Entity} from '@githubnext/projections-schemas'
import type {EntityChange} from '@githubnext/projections-renderer-sdk/presentation'
import type {ComparisonModel, FieldLine, StatusPart} from '@githubnext/projections-renderer-kit'
import {versionOf} from './versions.js'
import {shortFingerprintLength} from '../constants.js'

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

/** A source as `data.source` or each of `data.sources` records it, `{kind, host?}`. */
function readSource(source: unknown): PackageSource | undefined {
  if (!isRecord(source) || typeof source.kind !== 'string') return undefined
  return typeof source.host === 'string' ? {kind: source.kind, host: source.host} : {kind: source.kind}
}

/** A package's source (`data.source`, its first installed copy's), when it records one as `{kind, host?}`. */
export function sourceOf(entity: Entity | undefined): PackageSource | undefined {
  return readSource(entity?.data?.source)
}

/**
 * Every source a package's installed copies came from: `data.sources` when its copies came from different sources,
 * else its one `data.source`; none when it records none.
 */
export function sourcesOf(entity: Entity | undefined): PackageSource[] {
  const sources = entity?.data?.sources
  if (Array.isArray(sources)) return sources.flatMap(source => readSource(source) ?? [])
  const source = sourceOf(entity)
  return source ? [source] : []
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

/**
 * A package's source change: the sources only the base revision's copies came from (`before`) and only the head's
 * (`after`), each empty for a contents change, and a host it now comes from when no package of the base revision
 * came from it.
 */
export interface SourceChange {
  change: SourceChangeKind
  before: PackageSource[]
  after: PackageSource[]
  newHost?: string
  /** A contents change's integrity in each revision. */
  integrity?: {before: PackageIntegrity; after: PackageIntegrity}
}

/** Every host a revision's packages came from. */
export function sourceHosts(model: ComparisonModel, side: 'before' | 'after'): ReadonlySet<string> {
  const hosts = new Set<string>()
  for (const row of model.entities) {
    for (const source of sourcesOf(row[side])) if (source.host !== undefined) hosts.add(source.host)
  }
  return hosts
}

/** Whether two sources may be the same: the same kind, and the same host where both know it. */
function sameSource(a: PackageSource, b: PackageSource): boolean {
  return a.kind === b.kind && (a.host === undefined || b.host === undefined || a.host === b.host)
}

/**
 * A modified package's source change, if its source changed (see `SourceChangeKind`): a source one revision's copies
 * came from that none of the other's did, a `kind` change when the kinds differ, with `newHost` when a host it now
 * comes from is none of `baseHosts`, the hosts of the base revision's packages. Nothing when either revision doesn't
 * record a source, as an extraction from before sources were recorded doesn't; and a change of contents only at the
 * same version, under the same algorithm, since a new version always has new contents and a new algorithm (another
 * package manager) hashes the same contents differently.
 */
export function sourceChange(row: EntityChange<Entity>, baseHosts?: ReadonlySet<string>): SourceChange | undefined {
  if (row.status !== 'modified') return undefined
  const old = sourcesOf(row.before),
    current = sourcesOf(row.after)
  if (!old.length || !current.length) return undefined
  const before = old.filter(source => !current.some(other => sameSource(source, other))),
    after = current.filter(source => !old.some(other => sameSource(source, other)))
  if (before.length || after.length) {
    const kinds = (sources: PackageSource[]) => [...new Set(sources.map(source => source.kind))].toSorted().join(',')
    const change: SourceChangeKind = kinds(old) === kinds(current) ? 'host' : 'kind'
    const newHost = baseHosts && after.find(source => source.host !== undefined && !baseHosts.has(source.host))?.host
    return {change, before, after, ...(newHost === undefined ? {} : {newHost})}
  }
  const version = versionOf(row.before)
  if (version === undefined || version !== versionOf(row.after)) return undefined
  const was = integrityOf(row.before),
    now = integrityOf(row.after)
  if (!was || !now) return undefined
  if (was.algorithm !== now.algorithm || was.fingerprint === now.fingerprint) return undefined
  return {change: 'contents', before: [], after: [], integrity: {before: was, after: now}}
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
  integrity: 'integrity',
  newHost: 'Host new to this workspace',
} as const

/** What separates the sources of a package's copies on its card. */
const sourceSeparator = ', '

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
 * the base revision never used; or `Same version, different contents` and the integrity fingerprints, shortened
 * (`integrity sha512 9956e573 → sha512 05f72bb3`).
 */
export function sourceLines(change: SourceChange): FieldLine[] {
  if (change.change === 'contents') {
    const said: FieldLine = {key: sourceLineWords.contents, summary: true}
    const {integrity} = change
    if (!integrity) return [said]
    // The fingerprints, shortened as a commit is, show what changed: the extraction holds no hash to show.
    const short = (value: PackageIntegrity) => `${value.algorithm} ${value.fingerprint.slice(0, shortFingerprintLength)}`
    return [said, {key: sourceLineWords.integrity, before: short(integrity.before), after: short(integrity.after)}]
  }
  // A package whose copies gained or lost a source keeps the others: the line has only the side that has one.
  const text = (sources: PackageSource[]) => (sources.length ? sources.map(sourceText).join(sourceSeparator) : undefined)
  const moved: FieldLine = {key: sourceLineWords.changed, prose: true, before: text(change.before), after: text(change.after)}
  return change.newHost === undefined ? [moved] : [moved, {key: sourceLineWords.newHost, summary: true}]
}
