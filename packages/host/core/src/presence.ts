import {presenceLabel, subjectPresence, type SubjectPresence} from '@githubnext/projections-renderer-sdk/presentation'
import type {ViewSubject} from './model.js'
import type {SummaryFigure} from './summary.js'

/** Where a view's subject is (`subjectPresence`): one extraction's, or across a comparison's two. */
export function viewPresence(subject: ViewSubject): SubjectPresence {
  return subjectPresence(subject.mode === 'comparison' ? subject : {after: subject.extraction})
}

/**
 * A comparison's summary figures when it adds or removes what the projection describes: every item of it changes,
 * which the bar says once (`presenceLabel`, before the figures) rather than as each count's change, so its count
 * figures total the side that has it, with no changes. Facts are the renderer's and stay as sent. Other figures are
 * returned as they are.
 */
export function presenceFigures(subject: ViewSubject, figures: SummaryFigure[]): SummaryFigure[] {
  const change = subject.mode === 'comparison' ? viewPresence(subject).change : undefined
  if (change !== 'added' && change !== 'removed') return figures
  return figures.map(figure =>
    figure.type === 'count'
      ? {...figure, count: change === 'removed' ? figure.removed : figure.count, added: 0, removed: 0, modified: 0}
      : figure,
  )
}

/** A summary sentence led by where the subject is, when it isn't present throughout (`Added in this change · 7 jobs`). */
export function presenceSentence(sentence: string, presence: SubjectPresence | undefined): string {
  const lead = presenceLabel(presence)
  return lead ? [lead, sentence].filter(Boolean).join(' · ') : sentence
}
