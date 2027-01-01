import type {Diagnostic, ExtractionDocument, Verification} from '@githubnext/projections-schemas'
import {revisionAge, revisionLabelText, type ExtractionChoice, type RevisionFacts} from '@githubnext/projections-host'
import type {InspectorResultIdentity} from '../control.js'
import type {InspectorRevision} from '../types.js'
import {shortCommit} from '../constants.js'

export const workingTree = 'working-tree'

/** The pair-picker key of an extraction: its commit, or `working-tree`. */
export function revisionKey(document: ExtractionDocument): string {
  const revision = document.provenance.revision
  return revision.kind === 'working-tree' ? workingTree : revision.commit
}
const shaPattern = /^[0-9a-f]{40}$|^[0-9a-f]{64}$/iu
/** Whether `ref` is a full commit hash: 40 hexadecimal digits in a SHA-1 repository, 64 in a SHA-256 one. */
export const isFullCommit = (ref: string) => shaPattern.test(ref)
/**
 * Whether `ref` names `commit` by its hash: in full, or abbreviated as `git rev-parse --short` gives it (7 to 39 hex
 * digits, `5c95b54e0d1b`). Shorter hex names are left as refs: a branch may well be called `cafe`.
 */
const namesCommit = (ref: string, commit: string) =>
  shaPattern.test(ref) || ref === commit || (/^[0-9a-f]{7,39}$/iu.test(ref) && commit.toLowerCase().startsWith(ref.toLowerCase()))
/** How long ago an ISO date was (`revisionAge`): `just now`, `5 minutes ago`, `2 days ago`. */
export const age = revisionAge
/** The revisions a choice's facts are looked up in: the runner's list, or just a commit and its subject. */
type KnownRevisions = readonly (Pick<InspectorRevision, 'commit' | 'title' | 'date'> & Partial<Pick<InspectorRevision, 'ref' | 'kind'>>)[]

/**
 * A revision's parts as data (`RevisionFacts`), for a choice's `revision`: the working tree (and whether it has
 * uncommitted changes), or the commit by its ref (the short commit when the ref is one), with the commit's subject and
 * date when the runner listed it. The Inspector only tells the working tree from a commit, so any ref is a `commit`.
 */
export function choiceRevision(ref: string, document: ExtractionDocument, revisions: KnownRevisions = []): RevisionFacts {
  const revision = document.provenance.revision
  if (ref === workingTree || revision.kind === 'working-tree') {
    return {kind: 'working-tree', name: workingTree, uncommitted: revision.dirty}
  }
  // The working tree's entry carries HEAD's commit too, but not its subject.
  const known = revisions.find(item => item.commit === revision.commit && item.ref !== workingTree && item.kind !== 'working-tree')
  const name = namesCommit(ref, revision.commit) ? revision.commit.slice(0, shortCommit) : ref
  return {
    kind: 'commit',
    name,
    commit: revision.commit,
    ...(known?.title ? {subject: known.title} : {}),
    ...(known?.date ? {date: known.date} : {}),
  }
}

/**
 * A revision named for people, never a bare commit: its ref (or `Working tree`, or the short commit when the ref is
 * one), the commit's subject and its age when the runner listed it, for example `main · "Add auth" · 2 days ago`
 * (`revisionLabelText` of its facts, `choiceRevision`, in English).
 */
export function choiceLabel(ref: string, document: ExtractionDocument, revisions: KnownRevisions = [], now?: number): string {
  return revisionLabelText(choiceRevision(ref, document, revisions), undefined, now)
}
/** The CLI's message saying an extraction was supplied as extractor output, by its ID (`packages/cli/messages/en.json`). */
const suppliedOutputId = 'cli.supplied-output'
/** How that message's English starts: an extraction saved before `limitationEntries` is read by it. */
const suppliedPrefix = 'Supplied as extractor output in '
type Provenance = ExtractionDocument['provenance']

/** The file its limitations say a supplied extraction came from: its entries' words name it, else older English does. */
function suppliedPath(provenance: Provenance): string | undefined {
  const entries = provenance.limitationEntries
  if (entries) {
    // Any of an entry's messages may say it.
    const file = entries.flatMap(entry => entry.words ?? []).find(word => word.id === suppliedOutputId)?.args.file
    return typeof file === 'string' ? file : undefined
  }
  const limitation = provenance.limitations?.find(text => text.startsWith(suppliedPrefix))
  return limitation?.slice(suppliedPrefix.length).split('; ')[0]
}

/**
 * The file a supplied extraction came from (`show --from FILE -p ID`, `compare --before-extraction FILE -p ID`): no
 * extractor ran, so its revision names only the definition's.
 */
function suppliedFile(document: ExtractionDocument): string | undefined {
  if (document.provenance.execution || document.provenance.reproducibility !== 'unknown') return undefined
  const path = suppliedPath(document.provenance)
  if (path === undefined) return 'Supplied extraction'
  return (path.split(/[\\/]/u).pop() ?? '') || 'Supplied extraction'
}

/**
 * The label of a comparison's side in a picture of it: as a pair picker names it (`choiceLabel`, without the age, which
 * would date the picture) when its commit's `subject` is known, else `revisionLabel`'s.
 */
export function sideLabel(document: ExtractionDocument, subject: string | undefined): string {
  const revision = document.provenance.revision
  if (!subject || revision.kind === 'working-tree' || suppliedFile(document)) return revisionLabel(document)
  return choiceLabel(revision.ref, document, [{commit: revision.commit, title: subject}])
}

/** The label of an extraction, for example `HEAD~1 · 1a2b3c4d`, `Working tree` or the file it was supplied in. */
export function revisionLabel(document: ExtractionDocument): string {
  const revision = document.provenance.revision
  const supplied = suppliedFile(document)
  if (supplied) return supplied
  if (revision.kind === 'working-tree') return 'Working tree'
  const commit = revision.commit.slice(0, shortCommit)
  return namesCommit(revision.ref, revision.commit) ? commit : `${revision.ref} · ${commit}`
}
/** Each extraction's limitations as warnings: its entries' English, or an older extraction's `limitations`. */
export function limitations(choices: readonly ExtractionChoice[]): Diagnostic[] {
  return choices.flatMap(choice => {
    const {limitationEntries, limitations: english} = choice.document.provenance
    const [field, messages] = limitationEntries
      ? ['limitationEntries', limitationEntries.map(entry => entry.message)]
      : ['limitations', english ?? []]
    return messages.map(message => ({
      severity: 'warning' as const,
      code: 'EXTRACTION_LIMITATION',
      path: `/provenance/${field} (${choice.label})`,
      message,
    }))
  })
}
export function revisionOption(revision: InspectorRevision): string {
  if (revision.ref === workingTree) return `Working tree${revision.dirty ? ' (uncommitted changes)' : ''}`
  return `${revision.title} · ${revision.commit.slice(0, shortCommit)}`
}

/** A revision in the sidebar: the working tree, HEAD, a recent commit, or a ref someone added. */
export interface RevisionRow {
  /** The ref extracted, as requested. */
  ref: string
  label: string
  detail?: string
}
/** An extraction's state, per projection and revision. */
export interface RowState {
  status: 'queued' | 'running' | 'done' | 'failed' | 'canceled'
  jobId?: string
  started?: number
  ms?: number
  error?: string
  document?: ExtractionDocument
  /** What enforcing the projection's structural rules found in `document`, when it has a rules file. */
  verification?: Verification | undefined
  /** Why the projection's structural rules couldn't be enforced on `document`. */
  verificationError?: string | undefined
  /** What the job that extracted `document` noted, such as that the projection's files changed while it read them. */
  notices?: readonly string[] | undefined
  /** The definition revision it applied. */
  definition?: string
}

/** How a ref reads in the Explorer and status line: the working tree by name, a full commit hash shortened, else as written. */
export function refName(ref: string): string {
  if (ref === workingTree) return 'Working tree'
  return isFullCommit(ref) ? ref.slice(0, shortCommit) : ref
}
export const symbolic = (ref: string) => ref !== workingTree && !isFullCommit(ref)

/** The shown pair's extractions as a host reads them: each side's job and the result's identity. */
export function resultsOf(
  rows: Record<string, RowState> | undefined,
  marked: {a?: string | undefined; b?: string | undefined},
): Record<string, InspectorResultIdentity> {
  const results: Record<string, InspectorResultIdentity> = {}
  for (const ref of [marked.a, marked.b]) {
    const row = ref ? rows?.[ref] : undefined
    if (!ref || row?.status !== 'done') continue
    const provenance = (
      row.document as
        | {provenance?: {definitionDigest?: unknown; execution?: unknown; configuration?: InspectorResultIdentity['configuration']}}
        | undefined
    )?.provenance
    const execution = provenance?.execution as InspectorResultIdentity['execution'] | undefined
    const configuration = provenance?.configuration
    results[ref] = {
      ...(row.jobId ? {job: row.jobId} : {}),
      ...(typeof provenance?.definitionDigest === 'string' ? {definitionDigest: provenance.definitionDigest} : {}),
      ...(execution && typeof execution === 'object' ? {execution} : {}),
      ...(configuration && typeof configuration === 'object' ? {configuration} : {}),
    }
  }
  return results
}
