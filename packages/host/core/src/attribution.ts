import {codeSpan, type AttributionDifference, type ComparisonAttribution} from '@githubnext/projections-schemas'
import {attributionNamedFiles} from './constants.js'
import type {ViewSubject} from './model.js'

/**
 * A comparison's attribution notices: the `lead`, when what produced its extractions differs besides the code (their
 * configuration files, the extractor's identity version or its release), which qualifies every change and so leads the
 * view; and the `note`, when a side was saved before Projections recorded what produced it, which is unknown, never a
 * difference. `packages/schemas/fixtures/attribution-notices.json` holds this wording to the CLI's
 * (`artifact::attribution_notices`).
 */
export interface AttributionNotices {
  lead?: string
  note?: string
}

/** The configuration files a difference names, as code, each with how it differs when it isn't simply changed. */
function configurationFiles(difference: Extract<AttributionDifference, {part: 'configuration'}>): string {
  const named = [
    ...difference.changed.map(codeSpan),
    ...difference.added.map(path => `${codeSpan(path)} added`),
    ...difference.removed.map(path => `${codeSpan(path)} removed`),
  ]
  const shown = named.slice(0, attributionNamedFiles).join(', ')
  return named.length > attributionNamedFiles ? `${shown} and ${named.length - attributionNamedFiles} more` : shown
}

/** What one difference says, lowercase, to join with the others. */
function clause(difference: AttributionDifference): string {
  if (difference.part === 'configuration') return `the extractor's configuration changed (${configurationFiles(difference)})`
  const versions = `${codeSpan(difference.before)} → ${codeSpan(difference.after)}`
  if (difference.part === 'identity') return `the extractor writes IDs differently (identity version ${versions})`
  return `a different Projections release extracted each side (${versions})`
}

/** What the differences may account for, given how many changes the comparison asks its reviewer to look at. */
function consequence(reviewable: number | undefined, source: 'it' | 'them'): string {
  if (reviewable === undefined) return `its changes may come from ${source} rather than from the code`
  if (reviewable === 0) return 'no change shows'
  if (reviewable === 1) return `this change may come from ${source} rather than from the code`
  return `these ${reviewable} changes may come from ${source} rather than from the code`
}

/** The note for the sides saved before Projections recorded what produced them. */
function note(unrecorded: ComparisonAttribution['unrecorded']): string | undefined {
  if (unrecorded.length === 0) return undefined
  if (unrecorded.length === 1) {
    return `The ${unrecorded[0]} extraction was saved before Projections recorded what produced it, so whether its configuration or extractor release differs from the other side's is unknown.`
  }
  return 'Both extractions were saved before Projections recorded what produced them, so whether their configuration or extractor release differs is unknown.'
}

/**
 * The notices for a comparison's attribution (`ProjectionEngine.attribute`, a saved comparison's `attribution`), given
 * its `reviewable` changes (`ComparisonReview.reviewable`; without a review, the changes aren't counted).
 */
export function attributionNotices(attribution: ComparisonAttribution, reviewable: number | undefined): AttributionNotices {
  const said = attribution.differences.map(clause)
  const lead =
    said.length > 0
      ? `${said.join('; ').replace(/^./u, first => first.toUpperCase())}: ${consequence(reviewable, said.length === 1 ? 'it' : 'them')}.`
      : undefined
  const unrecorded = note(attribution.unrecorded)
  return {...(lead ? {lead} : {}), ...(unrecorded ? {note: unrecorded} : {})}
}

/** A view's attribution notices, from its comparison's attribution and review; none for an extraction or without one. */
export function subjectAttribution(subject: ViewSubject): AttributionNotices {
  if (subject.mode !== 'comparison' || !subject.attribution) return {}
  return attributionNotices(subject.attribution, subject.review?.reviewable)
}

/**
 * A view's other notices, without its attribution notices, which it shows apart: the lead before every other notice,
 * the note after them. A saved comparison's `notices` hold both already.
 */
export function withoutAttribution(notices: readonly string[], attribution: AttributionNotices): string[] {
  return notices.filter(notice => notice !== attribution.lead && notice !== attribution.note)
}
