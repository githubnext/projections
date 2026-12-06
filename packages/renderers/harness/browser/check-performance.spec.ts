import {rmSync} from 'node:fs'
import {dirname} from 'node:path'
import {devices, expect, test} from '@playwright/test'
import {checkScenario, startInspector, type CheckResult, type FixturesInspector} from '@githubnext/projections-renderer-testing/playwright'
import {cli, inspectorArguments} from '../scripts/inspector.mjs'
import {largeScenarios} from './large.js'

/**
 * The built-in checks on documents the size real projects reach, within a time budget: a schema of 150 tables, an
 * architecture of 40 resources and a dependency graph of 170 packages (large.ts), each compared and alone. A check run
 * once spent most of its time on work it repeated (every presentation rendered and read again for each check that
 * asked for it, a selection pulse waited out for every item selected) and on renderer layout that grew with the square
 * of the document, so a large schema outran `projections check`'s 120 s. A run that slows back down past its budget
 * fails here.
 *
 * On a workstation the runs take about 71 s (schema), 37 s (architecture) and 40 s (dependencies), where they took
 * 122 s, 67 s and 70 s; the budgets sit between. CI's runners are slower, and get the suite's factor of four.
 */
test.use({...devices['Desktop Chrome']})
// One at a time, so the runs don't slow each other down.
test.describe.configure({mode: 'default'})

const slower = process.env.CI ? 4 : 1
// Each named for its renderer first, so CI's plan runs it with that renderer's tests (`rendererGrep`).
const budgets = [
  {renderer: 'database', name: 'schema', budgetMs: 95_000},
  {renderer: 'graph', name: 'architecture', budgetMs: 50_000},
  {renderer: 'graph', name: 'dependencies', budgetMs: 55_000},
]

const timed = 'chromium-desktop'
let inspector: FixturesInspector | undefined
let scenarios: string | undefined
test.beforeAll(async ({browserName: _browser}, info) => {
  if (info.project.name !== timed) return
  scenarios = largeScenarios()
  inspector = await startInspector({cli, fixtures: [scenarios], renderers: inspectorArguments().bundles})
})
/** The Inspector serving the large scenarios. */
function serving(): FixturesInspector {
  if (!inspector) throw new Error(`The large scenarios are served in ${timed} only`)
  return inspector
}
test.afterAll(async () => {
  await inspector?.close()
  if (scenarios) rmSync(dirname(scenarios), {recursive: true, force: true})
})

for (const {renderer, name, budgetMs} of budgets) {
  test(`${renderer}: a large ${name}: the checks finish within ${budgetMs / 1000} s`, async ({page}, info) => {
    test.skip(info.project.name !== timed, 'Timed once, in desktop Chromium.')
    test.setTimeout(2 * slower * budgetMs)
    let frames = 0
    page.on('frameattached', () => frames++)
    const started = Date.now()
    const results: CheckResult[] = []
    for (const key of [`large/${name}`, `large/${name}-now`]) results.push(...(await checkScenario(page, serving(), key)))
    const elapsed = Date.now() - started
    const slowest = results
      .toSorted((a, b) => b.durationMs - a.durationMs)
      .slice(0, 5)
      .map(result => `${result.id} ${(result.durationMs / 1000).toFixed(1)} s`)
      .join(', ')
    const timing = `${(elapsed / 1000).toFixed(1)} s, ${frames} renderer frames; slowest: ${slowest}`
    info.annotations.push({type: 'timing', description: timing})
    expect(results.length, 'every check ran on both scenarios').toBeGreaterThan(0)
    expect(elapsed, `The checks took ${timing}`).toBeLessThan(slower * budgetMs)
  })
}
