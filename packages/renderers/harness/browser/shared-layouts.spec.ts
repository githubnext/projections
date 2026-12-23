import {devices, expect, test} from '@playwright/test'
import {atDensity} from '@githubnext/projections-renderer-testing/density'
import {checkScenario, type CheckResult} from '@githubnext/projections-renderer-testing/playwright'
import {harnessInspector} from '@githubnext/projections-renderer-harness/playwright'

/**
 * A check run lays out each picture once, in the first frame that shows it, and every later frame takes that layout
 * (`StageApi.runChecks`). The frames are the same either way, so the checks find exactly what they find when every
 * frame lays out its own: one revision, and a comparison, whose steps are laid out from the union's layout.
 */
test.use({...devices['Desktop Chrome'], ...atDensity(1)})

/**
 * What the checks find, but for what they read in the frames of a switch between the Changes scope and All (`Switching
 * …`): which frames of a move are drawn depends on the machine's timing, not on how the pictures are laid out.
 */
const findings = (results: readonly CheckResult[]) =>
  results.map(({durationMs: _, ...result}) => {
    const details = result.details.filter(detail => !detail.startsWith('Switching '))
    return {...result, details, status: details.length || !result.details.length ? result.status : 'pass'}
  })

for (const scenario of ['graph/module-graph-layered-now', 'graph/module-graph-layered']) {
  test(`${scenario}: the checks find the same with shared layouts as with each frame laying out its own`, async ({page}, info) => {
    test.skip(info.project.name !== 'chromium-desktop', 'Layouts are shared the same way in every browser; desktop Chromium is enough.')
    // Two whole check runs, one laying out in every frame: about three minutes for the comparison on one core.
    test.setTimeout(600_000)
    const separate = await checkScenario(page, harnessInspector(), scenario, {shareLayouts: false})
    expect(await page.evaluate(() => globalThis.projectionsStage.sharedLayouts())).toEqual({kept: 0, reused: 0})
    const shared = await checkScenario(page, harnessInspector(), scenario)
    const {kept, reused} = await page.evaluate(() => globalThis.projectionsStage.sharedLayouts())
    // Each picture was laid out once, and far more frames took a layout than laid one out.
    expect(kept).toBeGreaterThan(0)
    expect(reused).toBeGreaterThan(kept * 5)
    expect(findings(shared)).toEqual(findings(separate))
  })
}
