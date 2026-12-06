import {rmSync} from 'node:fs'
import {dirname} from 'node:path'
import {expect, test, type Page} from '@playwright/test'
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
 * On a workstation the runs take about 68 s (schema), 38 s (architecture) and 41 s (dependencies), where they took
 * 122 s, 67 s and 70 s; the budgets sit between. About 32 s of each is waiting out animations and pulses, whatever the
 * machine. CI's runners are slower, so there each gets a ceiling of three times the workstation's time instead.
 *
 * Timed runs must have the machine to themselves: sharing a four-core runner with three other workers once stretched
 * the schema's 68 s to 495 s. So they run in a project of their own (`performance`), one at a time, which CI gives a
 * job of its own: npm run test:browser -- --project=performance.
 */
// One at a time, so the runs don't slow each other down.
test.describe.configure({mode: 'default'})

// Each named for its renderer first, so CI's plan runs it with that renderer's tests (`rendererGrep`). `typicalMs` is
// the run's time on the workstation that set `budgetMs`.
const budgets = [
  {renderer: 'database', name: 'schema', budgetMs: 95_000, typicalMs: 68_000},
  {renderer: 'graph', name: 'architecture', budgetMs: 50_000, typicalMs: 38_000},
  {renderer: 'graph', name: 'dependencies', budgetMs: 55_000, typicalMs: 41_000},
]
/** A budget: the workstation's, or in CI three times its typical time. */
const allowed = ({budgetMs, typicalMs}: {budgetMs: number; typicalMs: number}) => (process.env.CI ? 3 * typicalMs : budgetMs)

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

let inspector: FixturesInspector | undefined
let scenarios: string | undefined
test.beforeAll(async () => {
  scenarios = largeScenarios()
  inspector = await startInspector({cli, fixtures: [scenarios], renderers: inspectorArguments().bundles})
})
test.afterAll(async () => {
  await inspector?.close()
  if (scenarios) rmSync(dirname(scenarios), {recursive: true, force: true})
})

/** Every check on the scenarios `keys`, with how long they took together. */
async function timedChecks(page: Page, keys: readonly string[]): Promise<{elapsed: number; results: [string, CheckResult[]][]}> {
  if (!inspector) throw new Error('The large scenarios are not served')
  const started = Date.now()
  const results: [string, CheckResult[]][] = []
  for (const key of keys) results.push([key, await checkScenario(page, inspector, key)])
  return {elapsed: Date.now() - started, results}
}

const seconds = (ms: number) => `${(ms / 1000).toFixed(1)} s`

for (const budget of budgets) {
  const {renderer, name} = budget
  const limit = allowed(budget)
  test(`${renderer}: a large ${name}: the checks finish within ${limit / 1000} s`, async ({page}, info) => {
    test.setTimeout(2 * limit)
    let frames = 0
    page.on('frameattached', () => frames++)
    const large = await timedChecks(page, [`large/${name}`, `large/${name}-now`])
    for (const [key, found] of large.results) {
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
    }
    const slowest = large.results
      .flatMap(([, found]) => found)
      .toSorted((a, b) => b.durationMs - a.durationMs)
      .slice(0, 5)
      .map(result => `${result.id} ${seconds(result.durationMs)}`)
      .join(', ')
    const timing = `large ${name}: ${seconds(large.elapsed)} of ${seconds(limit)} (${seconds(budget.typicalMs)} on a workstation); ${frames} renderer frames; slowest: ${slowest}`
    info.annotations.push({type: 'timing', description: timing})
    // In the output of every run, passing or not, so CI's logs record how long each took.
    console.log(timing)
    expect(large.elapsed, `The checks took ${timing}`).toBeLessThan(limit)
  })
}
