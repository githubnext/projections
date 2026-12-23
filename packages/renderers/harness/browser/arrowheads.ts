import {expect, test} from '@playwright/test'
import {openStage} from '@githubnext/projections-renderer-testing/playwright'
import {harnessInspector} from '@githubnext/projections-renderer-harness/playwright'
import {arrowContacts, contactIssues} from '../../kit/browser/invariants/contacts.js'
import {scenarios} from './scenarios.js'

/**
 * Every relationship's arrowhead touches its target card: its painted tip
 * (stroke and round joins included) meets the outer edge of the card's
 * painted border within half a CSS pixel, covering none of it and leaving no
 * gap. Measured from painted geometry in every renderer that draws heads
 * (the graph family, dependency injection and database), at Before, mid-way
 * and After of the progress modes and in diff mode's union (whose changed
 * cards draw a strong change edge), at device pixel ratios 1 and 2.
 */
const drawing = new Set(['graph', 'dependency-injection', 'database'])
/** Every arrowhead those renderers draw, whether or not `arrowContacts` can judge it. */
const heads = '.graph-link-head path.graph-arrowhead, [data-to-id] path[marker-end], path.database-arrowhead[data-head-of-link]'

// One test per scenario and mode, so each has its own time (a large graph never takes another scenario's) and its own
// page. Diff mode used to follow the animated checks in the same page, its renderer frame replacing theirs: tearing a
// renderer frame down mid-test sometimes stops Linux Chromium's compositor (Playwright's headless shell) for good, on
// the first commit after it, and the page with it. Arrowheads, not that teardown, are this check's subject.
/**
 * The checks at a device pixel ratio of `scale`, for a spec file that runs its pages at that density (`atDensity`): one
 * file per density, as each launches Chromium at its own.
 */
export function arrowheadTests(scale: number) {
  test.describe(`at a device pixel ratio of ${scale}`, () => {
    for (const {key} of scenarios.filter(item => drawing.has(item.directory) && !item.customComparator)) {
      test(`${key}: arrowheads touch their card's border without covering it, animated`, async ({page}) => {
        test.slow()
        let measured = 0
        const stage = await openStage(page, harnessInspector(), {scenario: key, progress: 0, comparisonMode: 'animated'})
        for (const progress of [0, 0.5, 1]) {
          await stage.seek(progress)
          const contacts = await stage.frame.locator('.pk').evaluate(arrowContacts)
          measured += contacts.length
          expect(contactIssues(contacts), `${key} at ${progress}`).toEqual([])
        }
        // Nothing measured is right only where nothing draws an arrowhead.
        if (!measured) {
          expect(await stage.frame.locator(heads).count(), `${key}: arrowheads drawn but not measured`).toBe(0)
        }
      })
      test(`${key}: arrowheads touch their card's border without covering it, in diff mode`, async ({page}) => {
        test.slow()
        const diff = await openStage(page, harnessInspector(), {scenario: key, comparisonMode: 'diff'})
        if ((await diff.state()).comparisonMode !== 'diff') return
        await diff.measure('settle')
        const contacts = await diff.frame.locator('.pk').evaluate(arrowContacts)
        expect(contactIssues(contacts), `${key} in diff mode`).toEqual([])
        if (!contacts.length) {
          expect(await diff.frame.locator(heads).count(), `${key} in diff mode: arrowheads drawn but not measured`).toBe(0)
        }
      })
    }
  })
}
