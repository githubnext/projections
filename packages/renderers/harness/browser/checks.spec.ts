import {devices, expect, test} from '@playwright/test'
import {allChecks} from '@githubnext/projections-renderer-testing'
import {checkScenario, type CheckId} from '@githubnext/projections-renderer-testing/playwright'
import {harnessInspector} from '@githubnext/projections-renderer-harness/playwright'
import {scenarios} from './scenarios.js'

/**
 * Known failures of the built-in checks, each with its cause. A listed check
 * must still fail, so fixing the renderer means removing its entry here.
 */
const knownIssues: Record<string, Partial<Record<CheckId, string>>> = {
  'graph/npm-bundler-migration': {
    'neutral-endpoints':
      "A package's \"+N dependents\" note counts the dependents of both revisions whose edges aren't drawn, so at either endpoint it can differ from that revision alone: html-webpack-plugin's removed edge to lodash is drawn, so Before shows lodash without the note its unchanged Before has.",
  },
  'graph/npm-mass-removal': {
    'neutral-endpoints':
      'A package\'s "+N dependents" note counts the removed admin app\'s edges at After, and cards share one width from both revisions, so @rspack/plugin-react-refresh wraps its name at a different dot than After alone draws it.',
  },
  'graph/bundler-rails-update': {
    'neutral-endpoints':
      'Cards share one width from both revisions: Rails\'s Before version, 7.1.3.4, is longer than 7.1.4, so at After its card is wider than After alone draws it and its "+1 dependents" note wraps at a different point.',
  },
  'graph/mix-phoenix-update': {
    'neutral-endpoints':
      'A package\'s "+N dependents" note counts the dependents whose edges aren\'t drawn, and an added edge is drawn: Oban arrives depending on ecto_sql, jason and postgrex, so at After their notes count one fewer than After alone, where those edges are unchanged and undrawn. Cards also share one width from both revisions, so LiveView (0.20.17 Before, 1.0.1 After) wraps its note at a different point.',
  },
  'github-actions/fanout': {
    'opens-fitted':
      "At phone width the view opens at the text floor on the top left corner of the cards it opens on (the kit's `contentStart`): of a diff's changes, the removed jobs at the top of the column and the trigger that links to them, at the far left; and at either side, of every card. A fan-out wider than the view puts that corner in the empty space above the trigger, so the diff opens with none of its changes in view and side by side opens scrolled away from its first card.",
  },
  'dependency-injection/wide': {
    'neutral-endpoints':
      "A card's service name is truncated to leave room for its lifetime pill as wide as either revision draws it: ArchiveTaskHandler's lifetime changes from Scoped to Transient, so at Before its IRequestHandler<ArchiveTaskCommand> is cut shorter than Before alone cuts it. (Its wrapped layer's arrows may also share runs, which the renderer's routing test lists.)",
  },
  'database/prisma-licensing': {
    'neutral-endpoints':
      'Every stage shares one card width, from the ranks of all of them: the arriving Refund table adds a rank, so at Before the cards are narrower than Before alone draws them and User.currentLicenseId wraps.',
  },
}

/**
 * The Inspector's built-in checks (neutral endpoints, still holds, per-step
 * highlighting scope, affordances, a host-drawn legend, no overflow at phone width,
 * the selection round trip, and colors, type and spacing from the theme) for every
 * built-in renderer scenario. They size their own frames, so each scenario's run
 * is once, in desktop Chromium. They are the suite's longest tests, so each
 * scenario's checks are split into parts, and the parts are spread over the
 * first three projects, which CI shards separately, so that no one project's
 * jobs take them all: all of graph/terraform-modules-nat-per-az's checks in one
 * test took three minutes on a workstation and outgrew `test.slow()`'s six minutes
 * on CI's Linux runners.
 */
test.use({...devices['Desktop Chrome']})
// Chromium, even in the WebKit project: no retry for WebKit's Wasm tier-up bug (webkit-wasm in the testing package).
test.describe.configure({retries: 0})
const projects = ['chromium-desktop', 'webkit-desktop', 'chromium-mobile']
const parts = 4
/** Every `parts`th check of the catalog, from `part`, so the slowest checks fall in different parts. */
const checksOf = (part: number) => allChecks.filter((_, index) => index % parts === part)

for (const [index, {key}] of scenarios.entries()) {
  for (let part = 0; part < parts; part++) {
    test(`${key}: built-in renderer checks pass (part ${part + 1} of ${parts})`, async ({page}, info) => {
      test.skip(info.project.name !== projects[(index * parts + part) % projects.length], 'Each check runs once, in desktop Chromium.')
      test.slow()
      const checks = checksOf(part)
      const known = Object.fromEntries(Object.entries(knownIssues[key] ?? {}).filter(([id]) => checks.some(check => check === id)))
      const results = await checkScenario(page, harnessInspector(), key, {checks})
      const failures = results.filter(result => result.status === 'fail')
      expect(
        failures.filter(result => !known[result.id]).flatMap(result => result.details.map(detail => `${result.title}: ${detail}`)),
      ).toEqual([])
      expect(
        Object.keys(known).filter(id => !failures.some(result => result.id === id)),
        'known issues that no longer fail; remove them',
      ).toEqual([])
    })
  }
}
