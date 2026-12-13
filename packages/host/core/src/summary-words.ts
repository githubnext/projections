// A summary figure in words: its count, and what pressing its toggles does.
import {summaryCountText, type SummaryDelta} from '@githubnext/projections-renderer-sdk/presentation'
import type {SummaryFigure} from './summary.js'

/**
 * `count` of a figure's items in its words: `3 tables`, or for a kind nothing names, the kind as written, `service (3)`
 * (`kindCountText`).
 */
export const figureText = (figure: Pick<SummaryFigure, 'noun' | 'kinds'>, count: number, locale?: string): string =>
  summaryCountText(count, figure.noun, locale, figure.kinds[0]?.kind ?? '')

/**
 * What pressing a filter toggle does, as its tooltip: `Show every item` while it is pressed, else `Show only the tables`,
 * or for a kind nothing names, `Show only service`.
 */
export const summaryToggleTitle = (figure: SummaryFigure, pressed: boolean): string => {
  if (pressed) return 'Show every item'
  return figure.noun ? `Show only the ${figure.noun.plural}` : `Show only ${figure.kinds[0]?.kind ?? 'these items'}`
}

/**
 * What pressing one of a count figure's change counts does: `Show every item` while it is pressed, else
 * `Show only the tables added`, or for a kind nothing names, `Show only service added`.
 */
export const summaryDeltaTitle = (figure: SummaryFigure, delta: SummaryDelta, pressed: boolean): string =>
  pressed ? 'Show every item' : `${summaryToggleTitle(figure, false)} ${delta}`
