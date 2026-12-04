import type {ComparisonReview} from '@githubnext/projections-schemas'

/**
 * A comparison's review in words, the one count of changes every view shows: its reviewable changes ("1 change",
 * "1,234 changes"), or "No changes" when nothing is reviewable, even if some values varied within tolerance. Read the
 * review the engine made (`ProjectionEngine.review`, a host's `ViewSubject.review`, a renderer's `init.review`) rather
 * than counting `comparison.changes`, which also lists changes that only varied within tolerance.
 */
export function reviewSentence(review: Pick<ComparisonReview, 'reviewable'>): string {
  const count = review.reviewable
  if (count === 0) return 'No changes'
  return `${count.toLocaleString()} ${count === 1 ? 'change' : 'changes'}`
}
