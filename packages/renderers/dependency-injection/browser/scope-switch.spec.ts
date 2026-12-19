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
  /** Whether a part of an arriving card took the focus on the first frame of the move. */
  var focusedMidMove: Promise<boolean> | undefined
  /** How many layers of raised links the canvas draws on the first frame of the move. */
  var raisedLayersMidMove: Promise<number> | undefined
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
  // On the first frame the move is under way (the canvas drawing past its bounds), a part of a card only All draws
  // takes the focus.
  await canvas.evaluate(svg => {
    const shown = new Set([...svg.querySelectorAll('[data-unit-id]')].map(card => card.getAttribute('data-unit-id')))
    globalThis.focusedPart = undefined
    globalThis.focusedMidMove = new Promise(resolve => {
      const look = () => {
        if (svg.style.overflow !== 'visible') {
          requestAnimationFrame(look)
          return
        }
        const card = [...svg.querySelectorAll('[data-unit-id]')].find(each => !shown.has(each.getAttribute('data-unit-id')))
        const part = card?.querySelector<SVGGElement>('[tabindex="0"]') ?? undefined
        part?.focus()
        globalThis.focusedPart = part
        resolve(part !== undefined && document.activeElement === part)
      }
      requestAnimationFrame(look)
    })
  })
  const cdp = await page.context().newCDPSession(page)
  await cdp.send('Emulation.setCPUThrottlingRate', {rate: slowCpu})
  await stage.filter(all)
  expect(await canvas.evaluate(() => globalThis.focusedMidMove), 'focused an arriving card mid-move').toBe(true)
  await expect.poll(() => canvas.evaluate(svg => svg.style.overflow)).toBe('')
  const kept = await canvas.evaluate(
    () => globalThis.focusedPart?.isConnected === true && document.activeElement === globalThis.focusedPart,
  )
  expect(kept, 'the same part keeps the focus').toBe(true)
})

test('the links a scope switch brings in are raised in one ranking with those already drawn', async ({page}, info) => {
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
  await canvas.evaluate(svg => {
    globalThis.raisedLayersMidMove = new Promise(resolve => {
      const look = () => {
        if (svg.style.overflow === 'visible') resolve(svg.querySelectorAll('.graph-links-raised').length)
        else requestAnimationFrame(look)
      }
      requestAnimationFrame(look)
    })
  })
  const cdp = await page.context().newCDPSession(page)
  await cdp.send('Emulation.setCPUThrottlingRate', {rate: slowCpu})
  await stage.filter(all)
  // Arriving links in a layer of their own would be ranked apart, an arriving one drawn over a selected one.
  expect(await canvas.evaluate(() => globalThis.raisedLayersMidMove), 'one layer of raised links mid-move').toBe(1)
})
