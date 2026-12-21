// A card's label as its card draws it: its lines of runs, each run in its font, a route's path after its method's pill.
import {identifier, keyed, labelRun, runsFormat, wrapAttribute, type LabelRun} from '@githubnext/projections-renderer-sdk/presentation'
import {cardTextMetrics, cardTextWidth} from '../../card-text.js'
import {leadsWithMethod, methodLineExtra, methodRoom} from '../../card-method.js'
import {runsAfter, runsText} from '../../run-slices.js'

/**
 * The font a label's `text` element sets: a label of one format is set in it whole (an identifier for code, the
 * label's sans for text), marked as that run (`labelRun`); a mixed one sets none, and each run its own (`LineRuns`).
 */
export function runsFont(runs: readonly LabelRun[]): object {
  const format = runsFormat(runs)
  if (format === 'mixed') return {}
  return {...(format === 'code' ? identifier : {}), ...labelRun(format)}
}

/**
 * A line's runs: its text, in the font its label's `text` sets, when the label has one format; else a `tspan` for each
 * run, in its own font and marked as its run.
 */
function LineRuns({runs, mixed}: {runs: readonly LabelRun[]; mixed: boolean}) {
  if (!mixed) return runs.map(run => run.text).join('')
  return keyed(runs, run => `${run.format}:${run.text}`).map(([key, run]) => (
    <tspan key={key} {...(run.format === 'code' ? identifier : {})} {...labelRun(run.format)}>
      {run.text}
    </tspan>
  ))
}

/** How far a label's line stands under the line before it: the pill's pitch under a first line that leads with one. */
function lineStep(index: number, pilled: boolean): number {
  if (index === 0) return 0
  const extra = pilled && index === 1 ? methodLineExtra(cardTextMetrics.labelLine) : 0
  return cardTextMetrics.labelLine + extra
}

/** A line's runs after the method its pill draws and the spaces after it; a line no pill leads is itself. */
export function afterMethod(line: readonly LabelRun[], method: string | undefined): LabelRun[] {
  const text = runsText(line)
  if (method === undefined || !text.startsWith(`${method} `)) return [...line]
  return runsAfter(line, text.length - text.slice(method.length).trimStart().length)
}

/**
 * A label's lines: its runs, or a line under the first for each line it wraps onto, each marked part of `wrap`. A first
 * line that leads with a method's pill room (`methodRuns`) starts its text after the pill (`methodRoom`), the method
 * itself said by the pill.
 */
export function LabelLines({
  lines,
  x,
  wrap,
  mixed,
  method,
  textScale,
}: {
  lines: readonly (readonly LabelRun[])[]
  x: number
  wrap: string
  mixed: boolean
  method?: string | undefined
  textScale: number
}) {
  const pilled = leadsWithMethod(lines.map(runsText), method)
  if (lines.length === 1 && !pilled) return <LineRuns runs={lines[0] ?? []} mixed={mixed} />
  const start = pilled ? cardTextWidth('x', 'mono', textScale) * methodRoom(method, textScale) : 0
  return keyed(lines, runsText).map(([key, line], index) => {
    const lead = pilled && index === 0
    return (
      <tspan key={key} x={x + (lead ? start : 0)} dy={lineStep(index, pilled)} {...(lines.length > 1 ? {[wrapAttribute]: wrap} : {})}>
        <LineRuns runs={lead ? afterMethod(line, method) : line} mixed={mixed} />
      </tspan>
    )
  })
}
