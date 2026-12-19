import {rmSync} from 'node:fs'
import {dirname} from 'node:path'
import {devices, expect, test, type Page, type TestInfo} from '@playwright/test'
import {selectedChecks} from '@githubnext/projections-renderer-testing'
import {
  checkScenario,
  startInspector,
  type CheckId,
  type CheckResult,
  type FixturesInspector,
} from '@githubnext/projections-renderer-testing/playwright'
import {cli, inspectorArguments} from '../scripts/inspector.mjs'
import {calibrate, factorRange, typicalReferenceMs, type Calibration} from './calibration.js'
import {largeScenarios} from './large.js'
import {scaffoldScenarios} from './scaffold.js'
import {scopeJumpDetail} from './scope-jumps.js'

/**
 * The built-in checks on documents the size real projects reach, within a time budget: a schema of 150 tables, an
 * architecture of 40 resources and a dependency graph of 170 packages (large.ts), each compared and alone. A check run
 * once spent most of its time on work it repeated (every presentation rendered and read again for each check that
 * asked for it, a selection pulse waited out for every item selected) and on renderer layout that grew with the square
 * of the document, so a large schema outran `projections check`'s 120 s. A run that slows back down past its budget
 * fails here. So does a slower run on the small projection `init` scaffolds (`scaffoldBudgets`).
 *
 * On a workstation the runs take about 68 s (schema), 38 s (architecture) and 41 s (dependencies), where they took
 * 122 s, 67 s and 70 s; the budgets sit between. A CI runner, alone, takes about 216 s, 66 s and 76 s: the database
 * renderer's checks are bound by the CPU, about 3.2 times slower there, the graph's about 1.8 times. CI's budgets sit
 * the same way, about a third above those, below what the old times would take there (390 s, 120 s and 130 s).
 *
 * CI's runners aren't all as fast: the same work takes about 1.4 times as long on the slowest a job lands on (its
 * cargo build, in the same job, takes 4m40s rather than 3m), so the budgets must hold there. As checks were added (each
 * loading its own views: stage-overflow, extraction-status, stage-frame, header-counts), the dependency graph's checks
 * grew there from 88 s to 103 s and failed. Checks that read a settled view now share its load (`settledReads` in the
 * testing package's presentations.ts), so a workstation takes about 81 s, 37 s and 45 s again, from 102 s, 48 s and
 * 50 s. The `scope-switch` check switches each document between Changes and All and back, waiting out each move: about
 * 4 s more for each graph on CI, whose budgets rose with it (the architecture's from 90 s to 98 s, the dependency
 * graph's from 100 s to 108 s). `link-shape` reads the routes of each document's switches too, recording two more: on a
 * workstation the graphs' checks went from about 46 s and 50 s to 54 s and 55 s, and their budgets rose with them (the
 * architecture's from 50 s to 58 s, the dependency graph's from 55 s to 60 s; on CI from 98 s to 112 s, and from 108 s
 * to 118 s).
 *
 * On CI the budgets are calibrated (calibration.ts): a fixed piece of browser work, timed first on the same runner, scales
 * them by how fast the runner is against a typical one, between 0.7 and 1.25 times. Over main's runs of December 2026
 * the three checks took from 0.7 to 1.1 times their median, together, as the runner varied; scaled so, each varied by
 * 6-16% at most, so the budgets hold on a slow runner and still catch a regression on a fast one.
 *
 * Timed runs must have the machine to themselves: sharing a four-core runner with three other workers once stretched
 * the schema's 68 s to 495 s. So they run in a project of their own (`performance`), one at a time, which CI gives a
 * job of its own: npm run test:browser -- --project=performance.
 */
// One at a time, so the runs don't slow each other down.
test.describe.configure({mode: 'default'})

// Each named for its renderer first, so CI's plan runs it with that renderer's tests (`rendererGrep`): a workstation's
// budget, and CI's.
const budgets = [
  {renderer: 'database', name: 'schema', budgetMs: 95_000, ciMs: 290_000},
  {renderer: 'graph', name: 'architecture', budgetMs: 58_000, ciMs: 112_000},
  {renderer: 'graph', name: 'dependencies', budgetMs: 60_000, ciMs: 118_000},
]

/**
 * Each scenario of the projection `projections init` scaffolds (scaffold.ts): six directories in the built-in graph
 * renderer, the working tree alone and HEAD → the working tree. `projections check` runs both for a new projection, so
 * a check that slows down on a small document slows every new projection's first check (#881); each is timed on its own.
 *
 * On a workstation the checks take about 8 s and 20 s (an Apple-silicon Mac); the budgets sit about a third above. On
 * CI they took 9.9-10.8 s and 26.1-29.1 s over three runs in December 2026, on runners calibrated at 0.98-1.09. Earlier
 * runs (on an older fixture and main) took about 80% as long on runners at 0.74-0.79 as on those at 1.08-1.13: much of
 * their time is the checks waiting on frames and on moves that run on a clock, so they follow the runner's speed far
 * less than the calibration does, and scaled down by it the fastest runner's budget would leave a fifth to spare. So a
 * runner's calibration stretches these budgets when it is slow but never shrinks them when it is fast, and CI's sit
 * about a third above the slowest run.
 */
const scaffoldBudgets = [
  {key: 'scaffold/now', name: 'working tree', budgetMs: 11_000, ciMs: 15_000},
  {key: 'scaffold/compared', name: 'HEAD → working tree', budgetMs: 27_000, ciMs: 39_000},
]

/**
 * What the checks find in the large documents, as the renderers draw them on main. A run must find exactly these, so one
 * that fails early (a load or measurement that throws fails its check at once) can't pass as a fast one. A listed check
 * must still fail, so fixing the renderer means removing its entry here.
 */
/** Why the large architecture alone fails `link-craft`: a card right under its boundary's heading (see checks.spec.ts). */
const headingOverCard =
  "A card stands right under its module's heading, with too little of its top beside the heading for the two arrowheads into it, so those routes cross the heading."

/**
 * Why the large architecture's comparison fails `link-craft`: in the diff one route (resource-2 → resource-1) runs along
 * module-2's outline, though the router's own boundary test keeps every route laid out the same way off it (#829).
 */
const diffOutlineRun =
  "In the diff, one route runs along a module's outline inside it, where the layout's own boundary test finds every route clear of it: the diff draws that route other than the layout tested it."

const knownIssues: Record<string, Partial<Record<CheckId, string>>> = {
  'large/architecture': {'link-craft': diffOutlineRun},
  'large/architecture-now': {'link-craft': headingOverCard},
  'large/schema': {
    'highlight-scope': 'After step 1 of 8, the foreign key FK_Table004_Table002 is emphasized, though step 4 is the one that changes it.',
  },
}

/**
 * The large documents' scope switches that jump in the long frame their layout takes: whether that frame is short
 * enough for `scope-switch` to read the jump depends on the machine, so each failure is waived when read, never required.
 */
const unsettledScopeJumps: Record<string, string> = {
  'large/schema':
    "Switching from the Changes scope to All, tables of a schema this large are drawn at their new places in one frame: the schema's own move (useFrameMorph) doesn't carry them; not yet investigated.",
}

/**
 * What `link-shape` reads in the frames of a scope switch's move (`Switching …`) in documents this large: which frames
 * a machine draws decides which it reads, and for a frame or two a route's end can sit a unit or two off its last run
 * (see checks.spec.ts's `graphMovingShape`), so each is waived when read, never required.
 */
const movingShapeOnly = (result: {id: string; details: readonly string[]}) =>
  result.id === 'link-shape' && result.details.every(detail => detail.startsWith('Switching '))

/**
 * That a document's run ran every check and found exactly its known issues (`knownIssues`), its machine-dependent
 * findings waived. With `conclusive`, no check may be inconclusive either: a check whose frame never answered did less
 * than it should have.
 */
function expectKnownFindings(key: string, found: readonly CheckResult[], {conclusive = false} = {}): void {
  expect(
    found.map(result => result.id),
    `${key}: every check ran`,
  ).toEqual(selectedChecks({}))
  const known = knownIssues[key] ?? {}
  expect(
    found
      .filter(result => result.status === 'fail' && !known[result.id])
      // Waived when read, never required, and only for its jumps: a switch that never lands still fails.
      .filter(result => !(result.id === 'scope-switch' && key in unsettledScopeJumps && result.details.every(scopeJumpDetail)))
      .filter(result => !movingShapeOnly(result))
      .map(result => `${result.title}: ${result.details[0] ?? ''}`),
    `${key}: the checks find only the known issues`,
  ).toEqual([])
  expect(
    Object.keys(known).filter(id => !found.some(result => result.id === id && result.status === 'fail')),
    `${key}: known issues that no longer fail; remove them`,
  ).toEqual([])
  if (conclusive) {
    expect(
      found.filter(result => result.status === 'inconclusive').map(result => `${result.title}: ${result.details[0] ?? ''}`),
      `${key}: every check concluded`,
    ).toEqual([])
  }
}

let inspector: FixturesInspector | undefined
let scenarios: string | undefined
/** On CI, this runner's speed against a typical one, which scales CI's budgets. */
let calibration: Calibration | undefined
/** The runner's calibration once `beforeAll` has made it: read through this, as each test is declared before it exists. */
const calibrated = () => calibration
test.beforeAll(async ({browser}) => {
  if (process.env.CI) {
    const page = await browser.newPage()
    calibration = await calibrate(page)
    await page.close()
    const applied = calibration.capped
      ? `capped at ${factorRange.most}: this runner is too slow for the timed checks to mean much, so they may fail`
      : `applied ${calibration.factor.toFixed(2)}`
    // In the output of every run, so CI's logs say how fast each runner was and what each budget became.
    console.log(
      `Calibration: the reference took ${calibration.referenceMs.toFixed(0)} ms (the median of 5), ${typicalReferenceMs} ms on a typical CI runner: factor ${calibration.raw.toFixed(2)}, ${applied}`,
    )
  }
  scenarios = largeScenarios()
  const scaffold = scaffoldScenarios(dirname(scenarios))
  inspector = await startInspector({cli, fixtures: [scenarios, scaffold], renderers: inspectorArguments().bundles})
})
test.afterAll(async () => {
  await inspector?.close()
  if (scenarios) rmSync(dirname(scenarios), {recursive: true, force: true})
})

/** Every check on the scenarios `keys`, with how long they took together. */
async function timedChecks(page: Page, keys: readonly string[]): Promise<{elapsed: number; results: [string, CheckResult[]][]}> {
  if (!inspector) throw new Error('The timed scenarios are not served')
  const started = Date.now()
  const results: [string, CheckResult[]][] = []
  for (const key of keys) results.push([key, await checkScenario(page, inspector, key)])
  return {elapsed: Date.now() - started, results}
}

const seconds = (ms: number) => `${(ms / 1000).toFixed(1)} s`

/**
 * Times every check on the scenarios `keys` against `nominal` (CI's budget at a typical runner's speed, scaled by this
 * runner's calibration, or only stretched by it when `stretchOnly`; a workstation's as it is), and fails, saying how
 * long they took, on any result but the known ones (or, when `conclusive`, any check that didn't conclude) or a run
 * past its budget.
 */
async function expectWithinBudget(
  page: Page,
  info: TestInfo,
  label: string,
  keys: readonly string[],
  nominal: number,
  {stretchOnly = false, conclusive = false}: {stretchOnly?: boolean; conclusive?: boolean} = {},
): Promise<void> {
  const runner = calibrated()
  const factor = runner && stretchOnly ? Math.max(1, runner.factor) : runner?.factor
  const limit = factor === undefined ? nominal : nominal * factor
  test.setTimeout(2 * limit)
  let frames = 0
  page.on('frameattached', () => frames++)
  const timed = await timedChecks(page, keys)
  const slowest = timed.results
    .flatMap(([, found]) => found)
    .toSorted((a, b) => b.durationMs - a.durationMs)
    .slice(0, 5)
    .map(result => `${result.id} ${seconds(result.durationMs)}`)
    .join(', ')
  const scaling = (applied: number) => {
    if (runner && applied !== runner.factor) {
      return `, × ${applied.toFixed(2)}: this runner's calibration of ${runner.factor.toFixed(2)} doesn't shrink it`
    }
    return `, × ${applied.toFixed(2)} for this runner's`
  }
  const budgetText =
    factor === undefined
      ? `${process.env.CI ? 'CI' : 'a workstation'}'s budget`
      : `CI's budget of ${seconds(nominal)} at a typical runner's speed${scaling(factor)}`
  const timing = `${label}: ${seconds(timed.elapsed)} of ${seconds(limit)} (${budgetText}); ${frames} renderer frames; slowest: ${slowest}`
  info.annotations.push({type: 'timing', description: timing})
  // In the output of every run, before anything is asserted, so CI's logs record how long each took, passing or not.
  console.log(timing)
  for (const [key, found] of timed.results) expectKnownFindings(key, found, {conclusive})
  expect(timed.elapsed, `The checks took longer than their budget: ${timing}`).toBeLessThan(limit)
}

for (const budget of budgets) {
  const {renderer, name} = budget
  const nominal = process.env.CI ? budget.ciMs : budget.budgetMs
  test(`${renderer}: a large ${name}: the checks finish within ${nominal / 1000} s`, async ({page}, info) => {
    await expectWithinBudget(page, info, `large ${name}`, [`large/${name}`, `large/${name}-now`], nominal)
  })
}

for (const budget of scaffoldBudgets) {
  const nominal = process.env.CI ? budget.ciMs : budget.budgetMs
  test(`graph: the init scaffold, ${budget.name}: the checks finish within ${nominal / 1000} s`, async ({page}, info) => {
    await expectWithinBudget(page, info, `init scaffold, ${budget.name}`, [budget.key], nominal, {
      stretchOnly: true,
      // A check that timed out did less than it should have, in less time: on a document this small, every one concludes.
      conclusive: true,
    })
  })
}

/**
 * What the page keeps of a check run, after each document, below which a late worker still starts. Checking several
 * large graphs in one page once kept a compiled copy of its renderer for each of the run's hundreds of frames, as each
 * had an address of its own (a fresh channel in its fragment), until V8 next reduced its memory: about 230 MB after the
 * large architecture and 290 MB after its one-revision document, measured so, and up to 490 MB of code and bytecode
 * between collections. A worker started then, a fresh graph layout's, couldn't compile and took the page down
 * (githubnext/projections#1474). The stage now gives its frames one channel, and the page keeps about 25 MB.
 */
const retainedLimitMb = 100
const mib = 1024 * 1024

// `gc()`: an ordinary full collection, which keeps what the page's own collections keep. The DevTools protocol's
// collections reduce memory, emptying V8's caches as well, so they would hide what the page holds between them.
const exposedGc = {args: ['--js-flags=--expose-gc']}

test(`graph: several large graphs checked in one page keep under ${retainedLimitMb} MB after each`, async ({playwright}, info) => {
  test.setTimeout(process.env.CI ? 900_000 : 400_000)
  if (!inspector) throw new Error('The large scenarios are not served')
  const browser = await playwright.chromium.launch(exposedGc)
  try {
    const page = await browser.newPage({...devices['Desktop Chrome']})
    const session = await page.context().newCDPSession(page)
    const retainedMb = async () => {
      await page.evaluate(() => {
        if (!globalThis.gc) throw new Error('gc() is not exposed: launch with --js-flags=--expose-gc')
        globalThis.gc()
      })
      const {usedSize} = await session.send('Runtime.getHeapUsage')
      return usedSize / mib
    }
    // As the issue found it: the architectures and the dependency comparison laid out once each, then a dependency
    // graph laid out afresh in every frame, with a worker of its own for each layout.
    const documents = [
      {key: 'large/architecture'},
      {key: 'large/architecture-now'},
      {key: 'large/dependencies'},
      {key: 'large/dependencies-now', shareLayouts: false},
    ]
    const kept: [string, number][] = []
    for (const {key, shareLayouts} of documents) {
      // A check that failed to load or measure did less than it should have, and would keep less: only the known
      // issues may fail, and every check must conclude.
      expectKnownFindings(key, await checkScenario(page, inspector, key, shareLayouts === false ? {shareLayouts} : {}), {conclusive: true})
      kept.push([key, await retainedMb()])
    }
    const description = kept.map(([key, mb]) => `${key} ${mb.toFixed(0)} MB`).join(', ')
    info.annotations.push({type: 'memory', description})
    console.log(`Kept after each document: ${description}`)
    for (const [key, mb] of kept) expect(mb, `${key}: what the page keeps after its checks`).toBeLessThan(retainedLimitMb)
  } finally {
    await browser.close()
  }
})
