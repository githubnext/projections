import {expect, test} from '@playwright/test'
import {openWorkbench} from '@githubnext/projections-renderer-testing/playwright'
import {harnessInspector} from '@githubnext/projections-renderer-harness/playwright'
import {scenarios} from './scenarios.js'

// One test per scenario, so each has its own time and the suite's shards and workers share them.
test('the gallery has every built-in scenario', () => {
  expect(scenarios.length).toBeGreaterThanOrEqual(40)
})

/**
 * Scenarios that take longest to open, which get twice the config's `expect` timeout to be ready. The hub-heavy module
 * graph routes 33 modules' long edges into two hubs: in WebKit on a two-core machine it took 11.7 to 15.1 s to be
 * ready, against 9.0 to 9.5 s for the next slowest (npm-express-5), and it outgrew the 30 s wait on CI's Linux WebKit.
 */
const slowToOpen = new Set(['graph/module-graph-hub-heavy-now'])

for (const {key} of scenarios) {
  test(`${key} opens in the gallery (fixtures mode) without renderer errors`, async ({page}) => {
    await openWorkbench(page, harnessInspector(), {scenario: key})
    const view = page.locator('.ph')
    const alerts = page.locator('main').getByRole('alert')
    const wait = slowToOpen.has(key) ? {timeout: process.env.CI ? 60_000 : 20_000} : {}
    // A renderer or comparator that fails shows an alert instead of a ready view: fail with what it says.
    await expect(view.and(page.locator('[data-renderer-status="ready"]')).or(alerts).first(), key).toBeAttached(wait)
    expect(await alerts.allInnerTexts(), `${key} reports no renderer or comparator problem`).toEqual([])
    await expect(view, key).toHaveAttribute('data-renderer-status', 'ready')
    // Every pane paints; a scenario opens in its renderer's default mode (diff when supported, else side by side).
    for (const pane of await view.locator('.ph-frame-host').all()) await expect(pane, key).toHaveAttribute('data-rendered-progress', /\d/u)
    const mode = await view.getAttribute('data-comparison-mode')
    if (mode === 'animated') {
      await expect(view).toHaveAttribute('data-rendered-progress', /\d/u)
      await page.getByRole('slider', {name: 'Transition'}).fill('100')
      await expect(view).toHaveAttribute('data-rendered-progress', '1')
    } else if (mode === 'diff') {
      // A diff is one static frame: no transition to move.
      await expect(page.getByRole('slider', {name: 'Transition'})).toHaveCount(0)
    }
    await expect(page.locator('main').getByRole('alert'), `${key} reports no renderer or comparator problem`).toHaveCount(0)
  })
}
