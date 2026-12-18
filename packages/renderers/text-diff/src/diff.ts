// The line diff of two outputs: the renderer SDK's (`lineDiff`), in the operations this renderer's rows read.
import {lineDiff, splitLines, type AlignLimits, type AlignStep, type Line} from '@githubnext/projections-renderer-sdk/presentation'

export {splitLines, type Line}

export type DiffOp = {kind: 'equal'; old: number; new: number} | {kind: 'delete'; old: number} | {kind: 'insert'; new: number}

export interface LineDiff {
  before: Line[]
  after: Line[]
  /** Every line of both sides once, in order; within a changed run, deletions precede insertions. */
  ops: DiffOp[]
  /** False when the size guard replaced the changed middle wholesale instead of finding a minimal diff. */
  minimal: boolean
}

/** Upper bounds on the work Myers' algorithm may do (`budget`, edit distance × lines compared) and the edit distance it searches (`maxDistance`). */
export type DiffLimits = AlignLimits

/** An alignment step as a line diff operation. */
function operation(step: AlignStep): DiffOp {
  if (step.op === 'same') return {kind: 'equal', old: step.before, new: step.after}
  if (step.op === 'removed') return {kind: 'delete', old: step.before}
  return {kind: 'insert', new: step.after}
}

/**
 * Line diff of two texts (the SDK's `lineDiff`). Lines are equal only when their text and their terminator match, so
 * line-ending and final-newline changes show as changed lines. Common leading and trailing lines are trimmed in linear
 * time; the middle is diffed with Myers' algorithm, within a work budget beyond which the middle is shown as wholly
 * replaced (`minimal: false`).
 */
export function diffLines(beforeText: string, afterText: string, limits: DiffLimits = {}): LineDiff {
  const {before, after, steps, minimal} = lineDiff(beforeText, afterText, limits)
  return {before, after, ops: steps.map(operation), minimal}
}
