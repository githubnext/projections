// A line diff of two texts, as the text-diff renderer draws one.
import {alignSequences, type AlignLimits, type AlignStep} from './align.js'
import {removalsFirst} from './steps.js'
import {splitLines, type Line} from './tokens.js'

/** A line diff of two texts (`lineDiff`): both texts' lines, and the steps that align them. */
export interface LineDiff {
  /** The lines of the text before. */
  before: Line[]
  /** The lines of the text after. */
  after: Line[]
  /** Every line of both sides once, by index, in order; within a run of changes, removals precede additions. */
  steps: AlignStep[]
  /** False when the limits replaced the changed middle wholesale instead of finding a minimal diff. */
  minimal: boolean
}

/** A line's key: its text and its terminator, so a line ending or final newline that changed is a changed line. */
const lineKey = (line: Line) => `${line.eol}\u0000${line.text}`

/**
 * A line diff of two texts. Lines are equal only when their text and their terminator match, so line-ending and
 * final-newline changes show as changed lines. Common leading and trailing lines are kept in linear time and the
 * middle is aligned in Myers' classic order (`alignSequences`), within `limits`, beyond which the middle shows as
 * wholly replaced (`minimal: false`).
 */
export function lineDiff(beforeText: string, afterText: string, limits: AlignLimits = {}): LineDiff {
  const before = splitLines(beforeText)
  const after = splitLines(afterText)
  const {steps, minimal} = alignSequences(before, after, lineKey, {...limits, ties: 'classic', trim: true})
  return {before, after, steps: removalsFirst(steps), minimal}
}
