import type {ExtractionDocument, Verification} from '@githubnext/projections-schemas'
import type {ViewSubject} from '@githubnext/projections-host'
import type {InspectorDefinitionList, InspectorJob} from '../types.js'
import type {InspectorAppProps, InspectorOpenedOn} from './props.js'
import {workingTree, type RowState} from './revisions.js'
import {maxExtracted} from '../constants.js'

export const extractedKey = (id: string, definition: string, ref: string) => JSON.stringify([id, definition, ref])

/** The rows a host restored (`initialResults`) for the projection it opened on. */
export function restoredRows(
  openedInitially: InspectorOpenedOn | undefined,
  initialResults: InspectorAppProps['initialResults'],
): Record<string, Record<string, RowState>> {
  const kept = openedInitially?.projection && initialResults ? Object.entries(initialResults) : []
  if (!kept.length) return {}
  const restored = kept.map(([ref, result]): [string, RowState] => [
    ref,
    {
      status: 'done',
      document: result.document as ExtractionDocument,
      definition: result.definition ?? workingTree,
      ...(result.job ? {jobId: result.job} : {}),
    },
  ])
  return {[openedInitially!.projection!]: Object.fromEntries(restored)}
}

/** Keeps each done extraction in `cache` (most recent last), at most `maxExtracted` of them. */
export function rememberExtracted(cache: Map<string, RowState>, rows: Record<string, Record<string, RowState>>) {
  for (const [id, refs] of Object.entries(rows)) {
    for (const [ref, row] of Object.entries(refs)) {
      if (row.status !== 'done' || !row.document || !row.definition) continue
      const key = extractedKey(id, row.definition, ref)
      if (cache.get(key) === row) continue
      cache.delete(key)
      cache.set(key, row)
    }
  }
  for (const key of [...cache.keys()].slice(0, Math.max(0, cache.size - maxExtracted))) cache.delete(key)
}

type Definition = InspectorDefinitionList['definitions'][number]

/**
 * A finished job's row state: done with its extraction, its verification and its job's notices, cancelled, or failed
 * with why. Another projection's extractor ran (an override, `runAs`): its extraction is this projection's (`own`), and
 * the job enforced this projection's rules on it (`rulesProjectionId`).
 */
export function jobOutcome(
  update: InspectorJob,
  target: {projection: string; runAs?: string | undefined},
  own: Definition | undefined,
): Partial<RowState> {
  if (update.status === 'completed' && update.extraction) {
    const document =
      target.runAs && target.runAs !== target.projection && own
        ? {
            ...update.extraction,
            projection: {
              ...update.extraction.projection,
              id: own.id,
              title: own.title ?? own.id,
              renderer: own.renderer,
            },
          }
        : update.extraction
    // A new extraction replaces the last one's verification and notices, with its own or none.
    return {
      status: 'done',
      document,
      verification: update.verification,
      verificationError: update.verificationDiagnostics?.map(diagnostic => diagnostic.message).join('\n'),
      notices: update.notices?.length !== undefined && update.notices.length > 0 ? update.notices : undefined,
    }
  }
  // `cancelled` is a CLI's before 0.16 (deprecations: runner-cancelled-status).
  if (update.status === 'canceled' || update.status === 'cancelled') return {status: 'canceled'}
  const message =
    update.status === 'completed'
      ? 'The extractor completed without an extraction.'
      : (update.diagnostics[0]?.message ?? 'Extraction failed.')
  return {status: 'failed', error: message}
}

/**
 * Why the projection's structural rules couldn't be enforced, as a notice. An agent's page (`viewer`) names no files,
 * so there it says only that they weren't, and where to find out why.
 */
export function rulesNotice(error: string, viewer: boolean): string {
  return viewer
    ? "The projection's structural rules couldn't be enforced, so no rule violations are shown: projections enforce says why."
    : `The projection's structural rules couldn't be enforced: ${error}`
}

/**
 * The notices of the extractions shown live (`before` too, in a comparison): what each one's job noted, and, for an
 * extraction shown alone, why its rules couldn't be enforced. Each stays with its extraction, whichever job ran last.
 */
export function shownNotices(
  showing: 'live' | 'artifact',
  subject: ViewSubject | undefined,
  rows: Record<string, RowState>,
  shown: {before: string | undefined; after: string | undefined},
  viewer: boolean,
): string[] {
  if (showing !== 'live' || !subject) return []
  const refs = subject.mode === 'comparison' ? [shown.before, shown.after] : [shown.after]
  return refs.flatMap(ref => {
    const row = ref ? rows[ref] : undefined
    const error = subject.mode === 'extraction' ? row?.verificationError : undefined
    return [...(row?.notices ?? []), ...(error ? [rulesNotice(error, viewer)] : [])]
  })
}

/**
 * The structural verification of the extraction shown live (the row of `after`), as `PresentedView`'s prop: a
 * comparison's sides and a saved artifact aren't verified here.
 */
export function shownVerification(
  showing: 'live' | 'artifact',
  subject: ViewSubject | undefined,
  rows: Record<string, RowState>,
  after: string | undefined,
): {verification?: Verification} {
  const verification = showing === 'live' && subject?.mode === 'extraction' && after ? rows[after]?.verification : undefined
  return verification ? {verification} : {}
}
