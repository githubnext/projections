import {rmSync} from 'node:fs'
import {dirname} from 'node:path'
import {devices, expect, test} from '@playwright/test'
import {allChecks} from '@githubnext/projections-renderer-testing'
import {
  checkScenario,
  startInspector,
  type CheckId,
  type CheckResult,
  type FixturesInspector,
} from '@githubnext/projections-renderer-testing/playwright'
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

/**
 * What the checks find in the large documents, as the renderers draw them on main. A run must find exactly these, so one
 * that fails early (a load or measurement that throws fails its check at once) can't pass as a fast one. A listed check
 * must still fail, so fixing the renderer means removing its entry here.
 */
const knownIssues: Record<string, Partial<Record<CheckId, string>>> = {
  'large/schema': {
    'highlight-scope': 'After step 1 of 8, the foreign key FK_Table004_Table002 is emphasized, though step 4 is the one that changes it.',
    'diff-neutral': "In the diff, Table000's unchanged Notes column is drawn in the muted colour, not as an unchanged comparison draws it.",
  },
  'large/dependencies': {
    'neutral-endpoints':
      "A package's \"+N dependents\" note counts the dependents whose edges aren't drawn, which differ between the revisions, so at Before lib-17 shows a note Before alone doesn't (as for graph/npm-bundler-migration in checks.spec.ts).",
    'opens-fitted': 'At 390 px, side by side at Before opens at the 8 px floor scrolled away from the start of its content.',
  },
}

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
    for (const key of [`large/${name}`, `large/${name}-now`]) {
      const found = await checkScenario(page, serving(), key)
      expect(
        found.map(result => result.id),
        `${key}: every check ran`,
      ).toEqual(allChecks)
      const known = knownIssues[key] ?? {}
      expect(
        found.filter(result => result.status === 'fail' && !known[result.id]).map(result => `${result.title}: ${result.details[0] ?? ''}`),
        `${key}: the checks find only the known issues`,
      ).toEqual([])
      expect(
        Object.keys(known).filter(id => !found.some(result => result.id === id && result.status === 'fail')),
        `${key}: known issues that no longer fail; remove them`,
      ).toEqual([])
      results.push(...found)
    }
    const elapsed = Date.now() - started
    const slowest = results
      .toSorted((a, b) => b.durationMs - a.durationMs)
      .slice(0, 5)
      .map(result => `${result.id} ${(result.durationMs / 1000).toFixed(1)} s`)
      .join(', ')
    const timing = `${(elapsed / 1000).toFixed(1)} s, ${frames} renderer frames; slowest: ${slowest}`
    info.annotations.push({type: 'timing', description: timing})
    expect(elapsed, `The checks took ${timing}`).toBeLessThan(slower * budgetMs)
  })
}
