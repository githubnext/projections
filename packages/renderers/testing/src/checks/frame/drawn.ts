// The drawn-reported check: a renderer says what it draws (the renderer message `drawn`) before it acknowledges painting.
import type {StageSubject} from '../../types.js'
import {primaryMode, type Checks} from '../support.js'
import {changedEntities} from '../comparison/support.js'

/**
 * How many of a subject's items a diff of it draws as changes, at least: the entities it adds, removes, modifies or
 * renames (`changedEntities`, as the other comparison checks count them). A comparison that only rewires relationships
 * may draw its changes at the items they join, or not, so it asks for none.
 */
const changes = (subject: StageSubject) => (subject.mode === 'comparison' ? changedEntities(subject.comparison).length : 0)

export const drawnChecks: Pick<Checks, 'drawn-reported'> = {
  async 'drawn-reported'(driver, subject, {modes}) {
    // The state as it was when the renderer acknowledged its first paint of the documents.
    const mode = primaryMode(subject, modes)
    const {drawn} = await driver.load(subject, {progress: 1, ...mode})
    if (!drawn) {
      return [
        "The renderer acknowledged painting without saying what it draws first: send `drawn` (the SDK's `client.drawn({items, changes})`) for every document before `rendered`. Kit renderers send it for the kit's cards, tables, groups and folds; report anything else they lay out with `useDrawnPart`.",
      ]
    }
    const said = `it said it draws ${drawn.items} items, ${drawn.changes} of them changes`
    // Only a diff draws every change at once: at progress 1, another mode shows the After revision, where a comparison
    // that only removes can rightly draw unchanged survivors and no change.
    const changed = mode.comparisonMode === 'diff' ? changes(subject) : 0
    if (changed > 0 && drawn.items > 0 && drawn.changes === 0) {
      return [`The comparison changes ${changed} items, but ${said}: count what it draws as a change.`]
    }
    return []
  },
}
