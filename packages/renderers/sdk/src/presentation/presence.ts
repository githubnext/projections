import type {Extraction} from '@githubnext/projections-schemas'

/** Whether what a projection describes (a workflow, a manifest, a schema file) exists at an extraction's revision. */
export type Presence = 'present' | 'absent'

/**
 * How a comparison's subject changes: `added` (absent before, present after), `removed` (present before, absent
 * after), `absent` (absent on both sides, or in the one extraction shown) or `present` (present throughout).
 */
export type PresenceChange = 'added' | 'removed' | 'absent' | 'present'

/** Where a subject exists across what a view shows (`subjectPresence`). */
export interface SubjectPresence {
  /** The before revision's presence; undefined for one extraction. */
  before?: Presence
  /** The after revision's presence, or the one extraction's. */
  after: Presence
  /** How the comparison changes the subject, or for one extraction whether it is `absent` or `present`. */
  change: PresenceChange
  /** The declared inputs missing from the absent sides, sorted: what doesn't exist. Empty when the subject is present. */
  missing: string[]
  /** Whether presence was inferred from `missingInputs` because an extraction didn't report it. */
  inferred: boolean
}

type PresenceSource = Pick<Extraction, 'entities' | 'relationships' | 'missingInputs'>

/**
 * Whether what an extraction describes exists at its revision. An extraction that reports its `presence` is taken at
 * its word; one that doesn't is inferred absent when it records missing inputs and holds no items, the same inference
 * the CLI's notices make (`artifact::presence`). The inference is wrong when only an auxiliary input is missing and the
 * subject happens to be empty, so prefer the reported presence wherever an extraction carries it.
 */
export function extractionPresence(extraction: PresenceSource): {presence: Presence; inferred: boolean} {
  // Extractions don't carry `presence` yet; once they do, what they report wins over the inference.
  const reported = 'presence' in extraction ? extraction.presence : undefined
  if (reported === 'present' || reported === 'absent') return {presence: reported, inferred: false}
  const absent = Boolean(extraction.missingInputs?.length) && !extraction.entities.length && !extraction.relationships.length
  return {presence: absent ? 'absent' : 'present', inferred: true}
}

/** Where the subject exists across one extraction (`after` alone) or a comparison's two. */
export function subjectPresence({before, after}: {before?: PresenceSource | undefined; after: PresenceSource}): SubjectPresence {
  const now = extractionPresence(after)
  const missingOf = (extraction: PresenceSource) => [...(extraction.missingInputs ?? [])]
  if (!before) {
    const absent = now.presence === 'absent'
    return {after: now.presence, change: absent ? 'absent' : 'present', missing: absent ? missingOf(after) : [], inferred: now.inferred}
  }
  const was = extractionPresence(before)
  const change: PresenceChange =
    was.presence === now.presence ? (now.presence === 'absent' ? 'absent' : 'present') : was.presence === 'absent' ? 'added' : 'removed'
  const missing = [
    ...new Set([...(was.presence === 'absent' ? missingOf(before) : []), ...(now.presence === 'absent' ? missingOf(after) : [])]),
  ].toSorted()
  return {before: was.presence, after: now.presence, change, missing, inferred: was.inferred || now.inferred}
}

/** Whether a side's subject is absent: `before` or `after` of a comparison, or (`undefined`) the one extraction's. */
export function sideAbsent(presence: SubjectPresence, side: 'before' | 'after' | undefined): boolean {
  return (side === 'before' ? presence.before : presence.after) === 'absent'
}
