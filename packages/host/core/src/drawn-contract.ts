// The renderer contract's rule that a renderer says what it draws with every paint: it sends `drawn` (the SDK's
// `DrawnSize`) for a document before it acknowledges painting it (`rendered`). Hosts and tools judge whether a picture can
// be read by what its renderer says it draws, never by counting what is on the page, so a renderer that doesn't say
// leaves them only the comparison's own counts. A host shows the breach as a renderer diagnostic (`paneDiagnostics`),
// and the renderer checks fail it (`drawn-reported`).
import {drawnRemedy, type DrawnSize} from '@githubnext/projections-renderer-sdk/protocol'

/** Whether a paint acknowledgement breaks the rule: the renderer hasn't said what it draws for the document it painted. */
export const paintsUndrawn = (reports: {readonly drawn?: DrawnSize | undefined}): boolean => reports.drawn === undefined

/**
 * The diagnostic a host shows for a renderer that painted a document without saying what it draws: the breach, then its
 * likely cause and what to do (the SDK's `drawnRemedy`).
 */
export const undrawnDiagnostic = `It painted without saying what it draws (the renderer message \`drawn\`), which every renderer sends before acknowledging a paint, so tools that judge the picture's size fall back to the comparison's own counts. ${drawnRemedy}`

/** A pane's renderer contract diagnostics: what its renderer breaks, other than the errors it reports. */
export function paneDiagnostics(pane: {readonly undrawn?: true | undefined}): string[] {
  return pane.undrawn ? [undrawnDiagnostic] : []
}
