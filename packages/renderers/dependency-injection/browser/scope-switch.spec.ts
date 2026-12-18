import {expect, test} from '@playwright/test'
import {openStage} from '@githubnext/projections-renderer-testing/playwright'
import type {FilterPayload} from '@githubnext/projections-renderer-sdk/protocol'
import {harnessInspector} from '@githubnext/projections-renderer-harness/playwright'

/**
 * A switch between the Changes scope and All moves the composition (`morphPicture`), what only the new scope draws
 * fading in (`Arriving`): a card reached by the keyboard as it arrives keeps the focus as the move ends.
 */

const changes: FilterPayload = {query: '', changesOnly: true, ids: null, scope: null}
const all: FilterPayload = {query: '', changesOnly: false, ids: null, scope: null}
/** How many times slower the CPU runs, so the move is still under way when the keyboard reaches the card. */
const slowCpu = 4

declare global {
  /** The part the test focused while the move was under way. */
  var focusedPart: Element | undefined
}

test('a card reached by the keyboard as a scope switch brings it in keeps the focus as the move ends', async ({page}, info) => {
  test.skip(info.project.name !== 'chromium-desktop', 'Reads one desktop browser.')
  const stage = await openStage(page, harnessInspector(), {
    scenario: 'dependency-injection/orders',
    width: 1280,
    height: 800,
    comparisonMode: 'diff',
    filter: changes,
    progress: 1,
  })
  const canvas = page.frameLocator('#stage-frame iframe').locator('.di-canvas')
  const before = await canvas.evaluate(svg => [...svg.querySelectorAll('[data-unit-id]')].map(card => card.getAttribute('data-unit-id')))
  const cdp = await page.context().newCDPSession(page)
  await cdp.send('Emulation.setCPUThrottlingRate', {rate: slowCpu})
  await stage.filter(all)
  // While the move is under way (the canvas drawing past its bounds), a part of a card only All draws takes the focus.
  const focused = await canvas.evaluate((svg, shown) => {
    const card = [...svg.querySelectorAll('[data-unit-id]')].find(each => !shown.includes(each.getAttribute('data-unit-id')))
    const part = card?.querySelector<SVGGElement>('[tabindex="0"]') ?? undefined
    part?.focus()
    globalThis.focusedPart = part
    return {moving: svg.style.overflow === 'visible', focused: part !== undefined && document.activeElement === part}
  }, before)
  expect(focused, 'focused an arriving card mid-move').toEqual({moving: true, focused: true})
  await expect.poll(() => canvas.evaluate(svg => svg.style.overflow)).toBe('')
  const kept = await canvas.evaluate(
    () => globalThis.focusedPart?.isConnected === true && document.activeElement === globalThis.focusedPart,
  )
  expect(kept, 'the same part keeps the focus').toBe(true)
})
