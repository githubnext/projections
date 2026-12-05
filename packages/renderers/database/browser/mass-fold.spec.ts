import {expect, test} from '@playwright/test'
import {openStage} from '@githubnext/projections-renderer-testing/playwright'
import {harnessInspector} from '@githubnext/projections-renderer-harness/playwright'

const fold = 'pk-mass:removed:table:'

test('14 tables removed together fold into one card that presents them to the host and opens in place', async ({page}) => {
  for (const comparisonMode of ['animated', 'diff'] as const) {
    const renderer = await openStage(page, harnessInspector(), {scenario: 'database/prisma-partners', comparisonMode, progress: 0})
    const card = renderer.frame.locator(`.database-table[data-entity-id="${fold}"]`)
    const button = card.locator('.database-fold-button')
    const program = renderer.frame.locator('.database-table[data-entity-id="table:/Program"]')
    await expect(card).toHaveCount(1)
    await expect(button).toHaveAttribute('title', 'Show 14 tables removed')
    await expect(button).toHaveAttribute('aria-expanded', 'false')
    await expect(card).toHaveAttribute('data-fold', 'closed')
    await expect(program).toHaveCount(0)
    const aliases: unknown = JSON.parse((await card.getAttribute('data-entity-aliases')) ?? '[]')
    expect(aliases).toEqual(expect.arrayContaining(['table:/Program', 'table:/FraudAlert', 'column:table%3A%2FCommission/amount']))
    // The host's selection and hover of a folded table find the card.
    await renderer.select('table:/Program')
    await expect(card).toHaveClass(/\bselected\b/u)
    await expect(card).toHaveAttribute('data-projections-ring-selected', /.*/u)
    await renderer.select(null)
    await renderer.hover('table:/Program')
    await expect(card).toHaveAttribute('data-projections-ring-hover', /.*/u)
    await renderer.hover(null)
    // Activating it opens the tables in place and selects nothing; again folds them.
    await button.click()
    await expect(program).toHaveCount(1)
    await expect(renderer.frame.locator('.database-table[data-entity-id^="table:/"]')).toHaveCount(16)
    await expect(button).toHaveAttribute('aria-expanded', 'true')
    await expect(button).toHaveAttribute('title', 'Hide 14 removed tables')
    expect((await renderer.state()).selections).toEqual([])
    await button.click()
    await expect(program).toHaveCount(0)
    // A click on the card outside its button (its status) does the same, and reports no item of its own.
    await card.locator('.database-status').dispatchEvent('click')
    await expect(program).toHaveCount(1)
    expect((await renderer.state()).selections).toEqual([])
    await button.click()
    await expect(program).toHaveCount(0)
  }
  // `--entity` on a folded table opens on its card.
  const focused = await openStage(page, harnessInspector(), {
    scenario: 'database/prisma-partners',
    progress: 0,
    focus: {id: 'table:/Program'},
  })
  await expect(focused.frame.locator(`.database-table[data-entity-id="${fold}"]`)).toBeInViewport()
})
