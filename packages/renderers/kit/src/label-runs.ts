// A label drawn run by run, each in the font its format declares (`labelRuns`): what a comparison row shows, how wide
// the runs are and how they wrap and are cut short on a card. Nothing here reads a label's words to choose a font.
import {labelRuns, normalizedRuns, type LabelRun, type LabelSource} from '@githubnext/projections-renderer-sdk/presentation'
import type {Entity} from '@githubnext/projections-schemas'
import type {ComparisonModel} from './model.js'
import {cardTextMetrics, labelCutMetrics} from './constants.js'
import {graphemeBoundaries} from './graphemes.js'

export type {LabelRun} from '@githubnext/projections-renderer-sdk/presentation'

/** Which end of a label gives way when it doesn't fit: its `end` (a name, read from its start) or its `start` (a path). */
export type LabelCut = 'start' | 'end'

const ellipsis = '…'

/** The card text style a run of `format` is drawn in: code in monospace, text in the semibold sans of a label. */
export const runStyle = (format: LabelRun['format']): 'mono' | 'label' => (format === 'code' ? 'mono' : 'label')

/** The advance of one character of a run of `format` on a card, at `textScale` times the default size. */
export function runAdvance(format: LabelRun['format'], textScale = 1): number {
  return (format === 'code' ? cardTextMetrics.monoAdvance : cardTextMetrics.labelAdvance) * textScale
}

/** How wide `runs` are on a card, each in its own font, in card units. */
export function labelRunsWidth(runs: readonly LabelRun[], textScale = 1): number {
  return runs.reduce((width, run) => width + run.text.length * runAdvance(run.format, textScale), 0)
}

/**
 * The comparison row label rule. A card is one row of both revisions, so its label keeps one font per run across them:
 * each revision's runs as declared when both revisions' runs have the same formats in the same order (a rename within
 * a task name in words stays in words, `GET /users` to `GET /orders` keeps its two fonts); otherwise both are drawn as
 * code, so a crossfade or a diff card's two names never switch font mid-animation. A row with one revision, or an
 * entity the model has no row for, has its own runs.
 */
export function rowLabelRuns(model: Pick<ComparisonModel, 'entities' | 'entityRow' | 'before' | 'after'>): (entity: Entity) => LabelRun[] {
  const rows = new Map(model.entities.map(row => [row.id, row]))
  const agree = new Map(
    model.entities.map(row => {
      if (!row.before || !row.after) return [row.id, true] as const
      const formats = [labelRuns(row.before, model.before), labelRuns(row.after, model.after)].map(runs =>
        runs.map(run => run.format).join(' '),
      )
      return [row.id, formats[0] === formats[1]] as const
    }),
  )
  return entity => {
    const id = model.entityRow.after.get(entity.id) ?? model.entityRow.before.get(entity.id) ?? entity.id
    const row = rows.get(id)
    const source: LabelSource = row?.after === entity || !row ? model.after : model.before
    const runs = labelRuns(entity, source)
    if (!row || agree.get(id) === true) return runs
    return normalizedRuns([{text: entity.label, format: 'code'}])
  }
}

/**
 * The lengths, in code units counted from the end a `cut` keeps, that a cut of `text` may keep: whole graphemes
 * (`graphemeBoundaries`), shortest first.
 */
function graphemeKeeps(text: string, cut: LabelCut): number[] {
  const boundaries = graphemeBoundaries(text)
  return cut === 'end' ? boundaries : boundaries.map(boundary => text.length - boundary).toReversed()
}

/**
 * Where a label is cut, in `ordered` (its runs counted from the end the cut keeps): the run the ellipsis is drawn in
 * and how many of that run's code units stay before it.
 */
interface RunCut {
  run: number
  keep: number
}

/** The run of `ordered` the code unit `offset` (counted from the end a cut keeps) is in, and how many of its units precede it. */
function runAt(ordered: readonly LabelRun[], offset: number): RunCut {
  let start = 0
  for (const [index, run] of ordered.entries()) {
    if (offset < start + run.text.length) return {run: index, keep: offset - start}
    start += run.text.length
  }
  return {run: ordered.length, keep: 0}
}

/**
 * The ellipsis cut rule. A cut keeps whole graphemes of the label, segmented whole (`graphemeKeeps`), as a grapheme
 * may span two runs. Its ellipsis takes the place of the first character cut, so it is drawn, and its width reserved,
 * in the font of the run that character is in. The cut keeps the most of the label whose kept runs (each character in
 * its run's advance, counted as the card's other text is, `cutText`) and ellipsis fit in `room`: as a code ellipsis
 * is wider than a text one, a cut whose ellipsis would land in a code run after a text one may move back into the
 * text, and a cut never overflows. Only when not even `labelCutMetrics.leastKept` graphemes and an ellipsis fit does
 * the label keep that many and overflow, its ellipsis after them in the font of their last character's run.
 */
function runCut(ordered: readonly LabelRun[], room: number, textScale: number, cut: LabelCut): RunCut {
  const label = (cut === 'end' ? ordered : ordered.toReversed()).map(run => run.text).join('')
  const keeps = graphemeKeeps(label, cut).filter(keep => keep < label.length)
  const least = keeps[Math.min(labelCutMetrics.leastKept, keeps.length - 1)] ?? 0
  let best: number | undefined
  // The run the first character cut is in, where it starts, and how wide the runs before it are.
  let run = 0
  let start = 0
  let width = 0
  for (const keep of keeps) {
    let current = ordered[run]
    while (current && keep >= start + current.text.length) {
      width += current.text.length * runAdvance(current.format, textScale)
      start += current.text.length
      run++
      current = ordered[run]
    }
    if (!current) break
    const advance = runAdvance(current.format, textScale)
    const kept = width + (keep - start) * advance
    if (kept > room) break
    if (keep >= least && kept + labelCutMetrics.ellipsisCharacters * advance <= room) best = keep
  }
  if (best !== undefined) return runAt(ordered, best)
  if (least === 0) return {run: 0, keep: 0}
  // Overflowing: the ellipsis follows the least kept graphemes, in the run their last character is in.
  const last = runAt(ordered, least - 1)
  return {run: last.run, keep: last.keep + 1}
}

/**
 * `runs` cut to fit `room` card units on one line, from the `end` (keeping the start) or the `start` (keeping the
 * end), with an ellipsis in the font of the run the cut lands in (`runCut`). Runs that fit come back whole.
 */
export function cutRuns(runs: readonly LabelRun[], room: number, textScale = 1, cut: LabelCut = 'end'): LabelRun[] {
  if (labelRunsWidth(runs, textScale) <= room) return normalizedRuns(runs)
  const normal = normalizedRuns(runs)
  const ordered = cut === 'end' ? normal : normal.toReversed()
  const at = runCut(ordered, room, textScale, cut)
  const kept: LabelRun[] = ordered.slice(0, at.run).map(run => ({text: run.text, format: run.format}))
  const run = ordered[at.run]
  if (run) {
    const piece = cut === 'end' ? run.text.slice(0, at.keep) : run.text.slice(run.text.length - at.keep)
    kept.push({text: cut === 'end' ? `${piece}${ellipsis}` : `${ellipsis}${piece}`, format: run.format})
  }
  return normalizedRuns(cut === 'end' ? kept : kept.toReversed())
}

/** What decides a card label's runs: the renderer's prose cards, and each entity's runs (see `GraphCanvasProps`). */
export interface CardLabelText {
  /** Whether a card's label is the renderer's own words (a summary card), drawn as text whole. */
  prose?: ((entity: Entity) => boolean) | undefined
  /** Each other card's label as runs; absent, the label is code whole. */
  labelRuns?: ((entity: Entity) => readonly LabelRun[]) | undefined
}

/**
 * The card label runs rule: a card the renderer marks as prose (`prose`, its own summary card) is text whole; any
 * other has the runs the renderer gives (`labelRuns`, by default as the extraction declares them, `rowLabelRuns`), or
 * is code whole.
 */
export function cardLabelRuns(text: CardLabelText): (entity: Entity) => readonly LabelRun[] {
  return entity => {
    if (text.prose?.(entity) === true) return normalizedRuns([{text: entity.label, format: 'text'}])
    return text.labelRuns?.(entity) ?? normalizedRuns([{text: entity.label, format: 'code'}])
  }
}
