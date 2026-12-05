import {
  extractionPresence,
  presenceChange,
  type PresenceSide,
  type PresenceTransition,
  type SidePresence,
} from '@githubnext/projections-schemas'

/** Where a subject exists across what a view shows (`subjectPresence`). */
export interface SubjectPresence {
  /** The before revision's presence; undefined for one extraction. */
  before?: SidePresence
  /** The after revision's presence, or the one extraction's. */
  after: SidePresence
  /**
   * How the comparison changes the subject (`presenceChange`), or for one extraction its presence: `added`, `removed`,
   * `absent` on both sides, `present`, or `unknown` when a side neither reports presence nor lets it be inferred.
   */
  change: PresenceTransition
  /**
   * The declared inputs each absent side lacks, sorted: what doesn't exist at that revision (`after` alone for one
   * extraction). A side that isn't absent lists none.
   */
  missing: {before?: string[]; after: string[]}
  /** Whether a side's presence was inferred because its extraction didn't report it. */
  inferred: boolean
}

/**
 * Where what a projection describes exists in one extraction (`after` alone) or across a comparison's two, read by the
 * schemas' `extractionPresence` and `presenceChange`, which mirror the engine's: a reported `presence` wins, and only
 * an extraction that omits it is inferred, absent when it names missing inputs and has no items. Adds each absent
 * side's missing inputs, which a view of that side names.
 */
export function subjectPresence({before, after}: {before?: PresenceSide | undefined; after: PresenceSide}): SubjectPresence {
  const missingOf = (side: PresenceSide, presence: SidePresence) =>
    presence === 'absent' ? [...(side.missingInputs ?? [])].toSorted() : []
  if (!before) {
    const {presence, inferred} = extractionPresence(after)
    return {after: presence, change: presence, missing: {after: missingOf(after, presence)}, inferred}
  }
  const pair = presenceChange(before, after)
  return {...pair, missing: {before: missingOf(before, pair.before), after: missingOf(after, pair.after)}}
}

/** Whether a side's subject is absent: `before` or `after` of a comparison, or (`undefined`) the one extraction's. */
export function sideAbsent(presence: SubjectPresence, side: 'before' | 'after' | undefined): boolean {
  return (side === 'before' ? presence.before : presence.after) === 'absent'
}

/**
 * A host's short words for where a view's subject is, naming no file, for a label or the lead of its summary bar:
 * `Added in this change`, `Removed in this change`, `Not in either revision` (absent on both sides of a comparison) or
 * `Not in this revision` (one extraction). Undefined while it is present throughout, or a side's presence is unknown.
 */
export function presenceLabel(presence: Pick<SubjectPresence, 'change' | 'before'> | undefined): string | undefined {
  switch (presence?.change) {
    case 'added':
      return 'Added in this change'
    case 'removed':
      return 'Removed in this change'
    case 'absent':
      return presence.before ? 'Not in either revision' : 'Not in this revision'
    default:
      return undefined
  }
}
