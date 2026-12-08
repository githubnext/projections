// The drawn-reported check: a renderer says what it draws (the renderer message `drawn`) before it acknowledges painting.
import type {StageSubject} from '../../types.js'
import {primaryMode, type Checks} from '../support.js'

/** A subject's changes a picture of it draws, as a change: those whose status isn't `unchanged` (a rename or variation). */
const changes = (subject: StageSubject) =>
  subject.mode === 'comparison' ? subject.comparison.changes.filter(change => change.status !== 'unchanged').length : 0

export const drawnChecks: Pick<Checks, 'drawn-reported'> = {
  async 'drawn-reported'(driver, subject, {modes}) {
    // The state as it was when the renderer acknowledged its first paint of the documents.
    const {drawn} = await driver.load(subject, {progress: 1, ...primaryMode(subject, modes)})
    if (!drawn) {
      return [
        "The renderer acknowledged painting without saying what it draws first: send `drawn` (the SDK's `client.drawn({items, changes})`) for every document before `rendered`. Kit renderers send it for the kit's cards, tables, groups and folds; report anything else they lay out with `useDrawnPart`.",
      ]
    }
    const said = `it said it draws ${drawn.items} items, ${drawn.changes} of them changes`
    const changed = changes(subject)
    if (changed > 0 && drawn.items > 0 && drawn.changes === 0) {
      return [`The comparison changes ${changed} items, but ${said}: count what it draws as a change.`]
    }
    return []
  },
}
