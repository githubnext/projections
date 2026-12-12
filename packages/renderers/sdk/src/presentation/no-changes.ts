import type {ProjectionNoun} from '@githubnext/projections-schemas'

/** What a projection says about itself for the words of a comparison without changes. */
export interface NoChangesSubject {
  /** The definition's title. */
  title: string
  /** What it tracks (`presentation.noun`), when its definition declares it. */
  noun?: ProjectionNoun | undefined
}

/** The words for a comparison without changes (`noChangesWords`). */
export interface NoChangesWords {
  /** `No workflow changes`, or without a noun `No changes tracked by “CI”`. */
  heading: string
  /** `Both revisions present the same items.`, whatever the projection tracks: it may track one or many. */
  detail: string
  /** The heading and the detail as one line, for text: `No workflow changes. Both revisions present the same items.` */
  sentence: string
}

/**
 * What a comparison without changes says, scoped to what the projection tracks, so it never reads as the change
 * changing nothing: "No request flow changes" with the definition's noun (`presentation.noun`), else "No changes
 * tracked by “Go request flows”" with its title. Both are used as written. The kit's `NoChanges` pane and the host's
 * summary say these words, and the CLI words `projections compare` alike
 * (`packages/schemas/fixtures/no-changes-wording.json` holds both to them).
 */
export function noChangesWords({title, noun}: NoChangesSubject): NoChangesWords {
  const heading = noun ? `No ${noun.singular} changes` : `No changes tracked by “${title}”`
  const detail = 'Both revisions present the same items.'
  return {heading, detail, sentence: `${heading}. ${detail}`}
}
