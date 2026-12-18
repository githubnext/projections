import {test, expect, type Page} from '@playwright/test'
import {explorer} from './harness.js'

async function open(page: Page, query: string) {
  await page.goto(explorer(query))
  await expect(page.locator('.ph-explorer .ph')).toBeVisible()
}

const lead = (page: Page) => page.getByRole('note', {name: 'Not only the code changed'})
const rendererBand = (page: Page) => page.locator('[data-band="renderer"]')
const about = (page: Page) => page.getByRole('dialog', {name: 'About this projection'})
/** About this projection's button, or More where a narrow toolbar holds it: where a dismissed notice sends focus. */
const aboutEntry = (page: Page) => page.locator('.ph-toolbar').locator('button.ph-info, button.ph-more').first()
/** Opens About this projection from the focused entry, through More where it is there. */
async function openAbout(page: Page) {
  const inMore = await aboutEntry(page).evaluate(button => button.classList.contains('ph-more'))
  await page.keyboard.press('Enter')
  if (inMore) await page.getByRole('dialog', {name: 'More'}).getByRole('button', {name: 'About this projection'}).click()
  await expect(about(page)).toBeVisible()
}
const height = (page: Page) => page.locator('.ph-workspace').evaluate(element => element.getBoundingClientRect().height)

test('a dismissed notice leaves the stage its height and moves to the end of About this projection', async ({page}) => {
  await open(page, 'recipe&renderer=none')
  await expect(rendererBand(page)).toContainText('is not available here')
  const before = await height(page)
  const bandHeight = await rendererBand(page).evaluate(element => element.getBoundingClientRect().height)
  const close = page.getByRole('button', {name: 'Dismiss the renderer notice'})
  // Named for the notice, and described by its words.
  await expect(close).toHaveAccessibleDescription(/is not available here/u)
  await close.click()
  await expect(rendererBand(page)).toHaveCount(0)
  // Focus goes to where the notice went, and the person is told.
  await expect(aboutEntry(page)).toBeFocused()
  await expect(page.getByText('The notice moved to About this projection.')).toBeAttached()
  expect(await height(page)).toBeCloseTo(before + bandHeight, 0)

  await openAbout(page)
  const notices = about(page).getByRole('region', {name: 'Notices'})
  await expect(notices).toContainText('is not available here')
  // The section ends the popover.
  expect(await about(page).evaluate(dialog => dialog.lastElementChild?.getAttribute('aria-label'))).toBe('Notices')
  await page.keyboard.press('Escape')
  await expect(about(page)).toHaveCount(0)

  // Dismissed from the keyboard, the lead joins it, in the order the bands had them.
  await lead(page).getByRole('button', {name: 'Dismiss the notice that not only the code changed'}).press('Enter')
  await expect(lead(page)).toHaveCount(0)
  await expect(aboutEntry(page)).toBeFocused()
  await openAbout(page)
  await expect(notices.locator('li')).toHaveCount(2)
  await expect(notices.locator('li').first()).toHaveAttribute('data-band', 'attribution')
  await expect(notices.locator('li').nth(1)).toHaveAttribute('data-band', 'renderer')
})

test('without About this projection, notices stay and offer no close button', async ({page}) => {
  await open(page, 'recipe&renderer=none&noInfo')
  await expect(rendererBand(page)).toBeVisible()
  await expect(page.getByRole('button', {name: /^Dismiss/u})).toHaveCount(0)
})

test('by default a dismissal lasts while the page is open', async ({page}) => {
  await open(page, 'renderer=none')
  await page.getByRole('button', {name: 'Dismiss the renderer notice'}).click()
  await expect(rendererBand(page)).toHaveCount(0)
  await page.reload()
  await expect(rendererBand(page)).toBeVisible()
})
