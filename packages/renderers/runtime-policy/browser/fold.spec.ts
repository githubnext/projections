import {readFileSync} from 'node:fs'
import {expect, test} from '@playwright/test'
import type {Extraction} from '@githubnext/projections-schemas'
import {openStage} from '@githubnext/projections-renderer-testing/playwright'
import {harnessInspector} from '@githubnext/projections-renderer-harness/playwright'

/**
 * The Unchanged rows control: Show (the default) lists every row; Fold, as a definition presets it, folds each run of
 * unchanged rows into one row and each unchanged hook's lane into one line, which opens in place and closes again,
 * while every change stays drawn.
 */
test('the Unchanged rows control folds unchanged rows and hooks, and a fold opens in place', async ({page}) => {
  const inspector = harnessInspector()
  const shown = await openStage(page, inspector, {scenario: 'runtime-policy/deployment-review', comparisonMode: 'diff', width: 1000})
  await shown.measure('settle')
  const listed = await shown.frame.locator('[data-change]').count()
  await expect(shown.frame.locator('.rp-fold')).toHaveCount(0)
  const tall = await shown.frame.locator('.rp-view').evaluate(view => view.getBoundingClientRect().height)

  const folded = await openStage(page, inspector, {
    scenario: 'runtime-policy/deployment-review-folded',
    comparisonMode: 'diff',
    width: 1000,
  })
  await folded.measure('settle')
  const frame = folded.frame
  await expect(frame.locator('.rp-fold')).toHaveText(['2 unchanged kernels', '1 unchanged hook', '3 unchanged hooks'])
  // Every change is still drawn; only unchanged rows fold.
  expect(await frame.locator('[data-change]').count()).toBe(listed)
  await expect(frame.locator('.rp-fold [data-change]')).toHaveCount(0)
  expect(await frame.locator('.rp-view').evaluate(view => view.getBoundingClientRect().height)).toBeLessThan(tall - 400)
  // A fold is a row of its table, as wide as the table, its label on one line.
  for (const fold of await frame.locator('.rp-fold').all()) {
    const [row, table] = await fold.evaluate(element => [
      element.getBoundingClientRect().width,
      (element.parentElement ?? element).getBoundingClientRect().width,
    ])
    expect(row).toBeCloseTo(table, 0)
    expect(await fold.locator('.pk-fold-label').evaluate(label => label.getClientRects().length)).toBe(1)
  }

  const hooks = frame.getByRole('button', {name: '3 unchanged hooks'})
  const lanes = await frame.locator('.rp-lane').count()
  await hooks.click()
  await expect(frame.getByRole('button', {name: 'Hide 3 unchanged hooks'})).toHaveAttribute('aria-expanded', 'true')
  await expect(frame.locator('.rp-lane')).toHaveCount(lanes + 3)
  await frame.getByRole('button', {name: 'Hide 3 unchanged hooks'}).click()
  await expect(frame.locator('.rp-lane')).toHaveCount(lanes)
})

test('the Changes scope never folds: it already leaves unchanged rows out', async ({page}) => {
  const stage = await openStage(page, harnessInspector(), {
    scenario: 'runtime-policy/deployment-review-folded',
    comparisonMode: 'diff',
    width: 1000,
  })
  await stage.measure('settle')
  await expect(stage.frame.locator('.rp-fold')).not.toHaveCount(0)
  const subject = stage.subject
  if (subject.mode !== 'comparison') throw new Error('the scenario is a comparison')
  const scope = subject.comparison.changes.flatMap(change => (change.status === 'unchanged' ? [] : [...change.before, ...change.after]))
  await stage.filter({query: '', changesOnly: true, ids: null, scope})
  await expect(stage.frame.locator('.rp-fold')).toHaveCount(0)
})

test('a side-by-side pane folds what the comparison leaves unchanged, not what its own revision draws alike', async ({page}) => {
  const inspector = harnessInspector()
  for (const pane of ['before', 'after'] as const) {
    const stage = await openStage(page, inspector, {
      scenario: 'runtime-policy/deployment-review-folded',
      comparisonMode: 'side-by-side',
      pane,
      width: 1000,
    })
    await stage.measure('settle')
    // Every workload's coverage changes, which a pane draws with no chip arriving or leaving: none of them folds.
    await expect(stage.frame.locator('.rp-fold', {hasText: 'workload'}), pane).toHaveCount(0)
    for (const workload of ['checkout-web', 'payments-api', 'settlement']) {
      await expect(stage.frame.locator('.rp-name', {hasText: workload}), `${pane}: ${workload}`).toBeVisible()
    }
    await expect(stage.frame.locator('.rp-fold', {hasText: 'unchanged kernels'}), pane).toHaveCount(1)
  }
})

const isExtraction = (value: unknown): value is Extraction =>
  typeof value === 'object' && value !== null && 'entities' in value && Array.isArray(value.entities) && 'relationships' in value

function credentials(): Extraction {
  const parsed: unknown = JSON.parse(
    readFileSync(new URL('../../../extractors/tetragon-policies/tests/fixtures/credentials/after.expected.json', import.meta.url), 'utf8'),
  )
  if (!isExtraction(parsed)) throw new Error('the credentials fixture is not an extraction')
  return parsed
}

test('a probe that moves to another hook keeps the hook it left drawn in the before pane', async ({page}) => {
  const before = credentials()
  const probe = 'probe:tetragon:TracingPolicyNamespaced:checkout:egress-audit/kprobe:tcp_connect'
  const left = 'hook:kprobe:tcp_connect'
  const joined = 'hook:kprobe:tcp_sendmsg'
  const hook = before.entities.find(entity => entity.id === left)
  if (!hook) throw new Error(`the fixture has no ${left}`)
  // The same probe, its message changed, now attached to a new hook; the hook it left stays, with no probe.
  const after: Extraction = {
    ...before,
    entities: [
      ...before.entities.map(entity => (entity.id === probe ? {...entity, data: {...entity.data, message: 'Outbound TCP send'}} : entity)),
      {...hook, id: joined, label: 'tcp_sendmsg', data: {...hook.data, symbol: 'tcp_sendmsg'}},
    ],
    relationships: before.relationships.map(relationship =>
      relationship.kind === 'attaches' && relationship.from === probe
        ? {...relationship, id: `attaches:${probe}:${joined}`, to: joined}
        : relationship,
    ),
  }
  const stage = await openStage(page, harnessInspector(), {
    renderer: 'runtime-policy',
    before,
    after,
    comparisonMode: 'side-by-side',
    pane: 'before',
    options: {unchanged: 'fold'},
    width: 1000,
  })
  await stage.measure('settle')
  await expect(stage.frame.locator(`[data-entity-id="${left}"]`)).toBeVisible()
  await expect(stage.frame.locator(`[data-entity-id="${probe}"]`)).toBeVisible()
})
