import {expect, test} from '@playwright/test'
import {openStage} from '@githubnext/projections-renderer-testing/playwright'
import {harnessInspector} from '@githubnext/projections-renderer-harness/playwright'
import {scenarios} from './scenarios.js'

/**
 * A change run's edge (`pk-region-run`) is one stroke on every side it draws: no side heavier than another, so a run
 * reads as one outline, mid-list or at a frame's edge. Neither its edge nor its own shadow draws one side apart from the
 * others (a shadow offset to one side draws that side alone, a bar). A side it draws as its own border (a column's
 * divider) is a stroke too. A selected row's accent bar is the selection's, not the run's.
 */
for (const {key} of scenarios) {
  test(`${key}: change runs are edged evenly on every side`, async ({page}, info) => {
    test.skip(info.project.name !== 'chromium-desktop', 'Computed styles are the same in every engine.')
    const stage = await openStage(page, harnessInspector(), {scenario: key, progress: 1, comparisonMode: 'diff', highlighting: 1})
    await stage.measure('settle')
    const uneven = await stage.frame.locator('body').evaluate(body => {
      // Each shadow's offsets (its first two lengths), split at the commas between shadows.
      const offsets = (shadows: string) =>
        shadows === 'none'
          ? []
          : shadows
              .split(/,(?![^(]*\))/u)
              .map(shadow => (shadow.replaceAll(/\([^)]*\)/gu, '').match(/-?[\d.]+px/gu) ?? []).slice(0, 2).map(Number.parseFloat))
      const found: string[] = []
      for (const run of body.querySelectorAll('.pk-region-run[data-change]:not(.selected)')) {
        const name = `${run.tagName.toLowerCase()}${run.getAttribute('data-entity-id') ? `[data-entity-id="${run.getAttribute('data-entity-id')}"]` : ''}`
        const own = getComputedStyle(run)
        for (const [where, shadows] of [
          ['edge', getComputedStyle(run, '::before').boxShadow],
          ['own shadow', own.boxShadow],
        ] as const) {
          if (offsets(shadows).some(offset => offset.some(value => Math.abs(value) > 0.01))) {
            found.push(`${name}: its ${where} draws one side (${shadows})`)
          }
        }
      }
      return [...new Set(found.map(line => line.replace(/\[data-entity-id="[^"]*"\]/u, '')))]
    })
    expect(uneven).toEqual([])
  })
}
