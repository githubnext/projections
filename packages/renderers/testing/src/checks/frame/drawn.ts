// The drawn-reported check: a renderer says what it draws (the renderer message `drawn`) before it acknowledges painting.
import {primaryMode, type Checks} from '../support.js'

/**
 * Requires the report, not particular counts: what a picture draws is the renderer's to say, and a view that
 * aggregates (a chart of line kinds over languages) can rightly draw no change for a comparison that has some.
 */
export const drawnChecks: Pick<Checks, 'drawn-reported'> = {
  async 'drawn-reported'(driver, subject, {modes}) {
    // The state as it was when the renderer acknowledged its first paint of the documents.
    const {drawn} = await driver.load(subject, {progress: 1, ...primaryMode(subject, modes)})
    if (drawn) return []
    return [
      "The renderer acknowledged painting without saying what it draws first: send `drawn` (the SDK's `client.drawn({items, changes})`) for every document before `rendered`. Kit renderers send it for the kit's cards, tables, groups and folds; report anything else they lay out with `useDrawnPart`.",
    ]
  },
}
