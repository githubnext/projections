// The decisions projection's fixed values: where the records live, how they are named and what a record holds, as
// .decisions/README.md describes them.

/** The records' directory, relative to the repository's root. */
export const RECORDS_DIRECTORY = '.decisions'

/** Files in the records' directory that aren't records. */
export const NOT_RECORDS = ['README.md']

/** Digits in a record's ID, which its file name starts with (`0027-no-merge-queue.md`). */
export const ID_DIGITS = 4

/** The kinds a record declares, each its entity's kind. */
export const RECORD_KINDS = ['decision', 'invariant', 'principle']

/** The entity kind of a record whose `kind` is missing or not one of `RECORD_KINDS`, so the rules can still see it. */
export const UNKNOWN_RECORD_KIND = 'record'

/** The entity kind of a path a record governs, and the prefix of its ID. */
export const PATH_KIND = 'path'
export const PATH_ID_PREFIX = 'path:'

/**
 * Hex digits of a governed path's `contents`, the digest of the files it matches: enough that two revisions' files
 * never share one by chance, short enough to read as old → new in a comparison.
 */
export const CONTENTS_DIGITS = 12

/** The relationship kinds. */
export const SUPERSEDES = 'supersedes'
export const LINKS_TO = 'links-to'
export const GOVERNS = 'governs'

/** The front matter fields that hold lists, as the records write them, and the `data` field each becomes. */
export const LIST_FIELDS = {
  supersedes: 'supersedes',
  superseded_by: 'supersededBy',
  keywords: 'keywords',
  paths: 'paths',
  links: 'links',
}

/** The heading of the optional section that lists rejected alternatives, each `<alternative>: <reason>`. */
export const REJECTED_ALTERNATIVES = 'Rejected alternatives'

/** The heading of the section whose first paragraph is the record's statement. */
export const DECISION_SECTION = 'Decision'

/** The names of the default pipeline's stages (rows.mjs), in order: stable, so a team's pipeline can name them. */
export const STAGE_RECORDS = 'records'
export const STAGE_PATHS = 'paths'
export const STAGE_SUPERSESSION = 'supersession'
export const STAGE_LINKS = 'links'
export const STAGE_GOVERNANCE = 'governance'

/** The extraction's domain schema. */
export const SCHEMA = 'graph/v0'
