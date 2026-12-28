// A summary figure's noun in the viewer's language: a renderer names the definition's noun a count is in
// (`SummaryCountNoun.definition`), and the host words it from the definition's catalogs (decision 0099).
import {definitionNoun, frameMessages} from '@githubnext/projections-renderer-sdk/presentation'
import type {FrameCatalog} from '@githubnext/projections-renderer-sdk/protocol'
import type {SummaryFigure} from './summary.js'

/**
 * `figures` with each count's noun that names the definition's (`noun.definition`) as the first locale of `locale`'s
 * chain words it in the definition's `catalogs`, its forms, grammar and locale included (`definitionNoun`). Only the
 * words a figure says change: the figures are grouped, counted and filtered by the renderer's own words beforehand
 * (`summaryFigures`), so the viewer's language never changes what a figure counts. A noun no catalog of the chain words
 * keeps the renderer's English, and without catalogs `figures` are as they came.
 */
export function definitionNouns(
  figures: SummaryFigure[],
  catalogs: Readonly<Record<string, FrameCatalog>> | undefined,
  locale: string,
): SummaryFigure[] {
  // The catalogs a frame of the locale is sent, so the bar says what the frame says.
  const messages = frameMessages(catalogs, locale)
  if (!messages) return figures
  const environment = {locale, messages}
  return figures.map(figure => {
    // The first of its kinds' pointers that a catalog of the chain words, whichever kind the figure started with.
    const pointers = figure.kinds.flatMap(kind => (kind.definition === undefined ? [] : [kind.definition]))
    const noun = pointers.map(pointer => definitionNoun(environment, pointer)).find(found => found !== undefined)
    if (noun) return {...figure, noun}
    else return figure
  })
}
