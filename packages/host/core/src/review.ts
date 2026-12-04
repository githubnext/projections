import {reviewSentence, variedWithin} from '@githubnext/projections-renderer-sdk/presentation'
import type {ChangeStatus} from '@githubnext/projections-schemas'
import type {Row, ViewSubject} from './model.js'

const plural = (count: number, one: string, many: string) => `${count.toLocaleString()} ${count === 1 ? one : many}`

/**
 * The text views' opening sentences about a comparison. First its review (`ViewSubject.review`): that nothing changed,
 * or its reviewable changes in words (`reviewSentence`) with its steps and those changes by status, identity-only
 * ones (renamed, split or merged, content unchanged) last; without a review, nothing. Then how many of the listed
 * `rows` are unchanged, changes that only varied within tolerance included, and how many of those varied.
 */
export function comparisonLead(subject: Extract<ViewSubject, {mode: 'comparison'}>, rows: readonly Row[]): string {
  const {review} = subject
  const unchanged = rows.filter(row => row.step === undefined)
  const varied = unchanged.filter(row => variedWithin(row)).length
  const items = `${plural(unchanged.length, 'item is', 'items are')} unchanged${varied ? `, ${varied.toLocaleString()} of them varied within tolerance` : ''}.`
  if (!review) return items
  if (review.status === 'unchanged') return `The two extractions are equivalent: nothing changed. ${items}`
  // Every reviewable change is in one step; changes that only varied are in none. Counted from the changes, not rows of
  // the whole extraction, since the text views call this on every playback update.
  const stepped = new Set(subject.comparison.steps.flatMap(step => step.changes))
  const counts: Record<ChangeStatus, number> = {added: 0, removed: 0, modified: 0, unchanged: 0}
  for (const change of subject.comparison.changes) if (stepped.has(change.id)) counts[change.status] += 1
  const identityOnly = review.reviewable - review.content
  const steps = plural(subject.comparison.steps.length, 'step', 'steps')
  return `${reviewSentence(review)} in ${steps}: ${counts.added} added, ${counts.removed} removed, ${counts.modified} modified${identityOnly ? `, ${identityOnly} identity-only` : ''}. ${items}`
}
