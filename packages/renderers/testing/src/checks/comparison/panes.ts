// The check of a comparison's held panes: each marks its own side's changes, with its edge and band in one hue.
import type {ChangeFamily, PaneMark} from '../../types.js'
import {Skip, limit, type Checks} from '../support.js'
import {changedEntities} from './support.js'

const named = (families: readonly ChangeFamily[]) => (families.length ? families.join(' and ') : 'neutral')

export const paneChecks: Pick<Checks, 'pane-marks'> = {
  async 'pane-marks'(driver, subject, {modes}) {
    if (subject.mode !== 'comparison') throw new Skip('Single extractions have no panes.')
    if (!modes.some(mode => mode === 'side-by-side' || mode === 'swipe')) {
      throw new Skip('The renderer presents comparisons in no held pane (side by side or swipe).')
    }
    if (!changedEntities(subject.comparison).length) throw new Skip('The comparison changes no entities.')
    const failures: string[] = []
    // As a host presents its held panes: in one of the two-pane modes the renderer declares.
    const comparisonMode = modes.includes('side-by-side') ? 'side-by-side' : 'swipe'
    for (const pane of ['before', 'after'] as const) {
      await driver.load(subject, {progress: pane === 'before' ? 0 : 1, highlighting: 1, pane, comparisonMode})
      await driver.measure('settle')
      const where = pane === 'before' ? 'In the Before pane' : 'In the After pane'
      // Before marks removals and changes; After additions and changes. The other side's arrivals or departures are
      // never marked there.
      const [foreign, word, own] =
        pane === 'before'
          ? (['added', 'Added', 'its removals and changes'] as const)
          : (['removed', 'Removed', 'its additions and changes'] as const)
      for (const mark of await driver.measure<PaneMark[]>('paneMarks')) {
        if (mark.words.includes(word) || mark.edge.includes(foreign) || mark.band.includes(foreign)) {
          failures.push(
            `${where}, "${mark.id}" is marked ${foreign}: a pane marks only ${own}, so ${foreign} items are marked only in the other pane.`,
          )
        }
        const disagree = mark.band.some(family => !mark.edge.includes(family)) || mark.edge.some(family => !mark.band.includes(family))
        // Only a card that shows its status has a band to agree with its edge.
        if (mark.card && mark.shown.length && disagree) {
          failures.push(
            `${where}, "${mark.id}" (${mark.element}) says ${mark.shown.join(', ')} with its band ${named(mark.band)} but its edge ${named(mark.edge)}: a changed card carries its status border, band and tint in one hue, as in the diff (the kit's EntityCard and graph cards do), or all neutral when it holds changes.`,
          )
        }
        if (failures.length >= limit) break
      }
    }
    return failures.slice(0, limit)
  },
}
