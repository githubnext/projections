import {expect, test, type Page} from '@playwright/test'
import {openStage} from '@githubnext/projections-renderer-testing/playwright'
import type {FilterPayload} from '@githubnext/projections-renderer-sdk/protocol'
import {harnessInspector} from '@githubnext/projections-renderer-harness/playwright'

/**
 * A switch between the Changes scope and All moves the workflow (`morphLayout`), keeping the card in view where it was
 * (the kit's `useKeptView`): the person can still pan while it moves, and switching back before it lands moves back.
 */

const changes: FilterPayload = {query: '', changesOnly: true, ids: null, scope: null}
const all: FilterPayload = {query: '', changesOnly: false, ids: null, scope: null}
/** A workflow taller than the stage in All, so the view can be panned while it moves. */
const scenario = 'github-actions/many'
/** How far the person pans while the workflow moves, CSS px. */
const pan = 60
/**
 * How far a card or arrow may move away from where it rests again once it heads there, CSS px: a pixel's rounding.
 * Further, it was drawn somewhere else in between, as at rest before moving back.
 */
const backtrack = 2
/** How far some card or arrow is drawn from where it rests, CSS px, for a recording to hold a move rather than a still. */
const movedPx = 20
/**
 * How many times slower the CPU runs while the person switches back: slow enough that the switch back lands inside a
 * step of the move under way, as on a busy machine, where a move that kept stepping drew the new view at rest between
 * the next move's frames.
 */
const slowCpu = 6

declare global {
  /** The cards drawn before a scope switch, in each frame it is laid out, and once it lands. */
  var cardsAcrossSwitch: Promise<{before: string[]; busy: string[][]}> | undefined
}

async function open(page: Page) {
  const stage = await openStage(page, harnessInspector(), {
    scenario,
    width: 1280,
    height: 800,
    comparisonMode: 'diff',
    filter: changes,
    progress: 1,
  })
  await rested(page)
  return stage
}

const scroll = (page: Page) => page.frameLocator('#stage-frame iframe').locator('.gha-scroll')

/** Where every card is drawn, joined: the same from one read to the next once the workflow rests. */
const cards = (page: Page) =>
  page
    .frameLocator('#stage-frame iframe')
    .locator('.gha-canvas')
    .evaluate(canvas => [...canvas.querySelectorAll('[data-gha-node]')].map(node => JSON.stringify(node.getBoundingClientRect())).join(';'))

/** Resolves once the workflow has stopped moving: its cards drawn in the same places twice running. */
async function rested(page: Page): Promise<void> {
  let last = ''
  await expect
    .poll(async () => {
      const now = await cards(page)
      const same = now === last
      last = now
      return same
    })
    .toBe(true)
}

/** Switches to All and, once the new layout is drawn, `during` runs while it moves; resolves with where it rests. */
async function switchToAll(page: Page, stage: Awaited<ReturnType<typeof open>>, during?: () => Promise<void>) {
  await stage.filter(all)
  await expect(scroll(page)).not.toHaveAttribute('aria-busy', 'true')
  await during?.()
  await rested(page)
  return scroll(page).evaluate(element => element.scrollTop)
}

test('panning while a scope switch moves the workflow keeps the pan', async ({page}, info) => {
  test.skip(info.project.name !== 'chromium-desktop', 'Reads one desktop browser.')
  const still = await switchToAll(page, await open(page))
  const panned = await switchToAll(page, await open(page), () =>
    scroll(page).evaluate((element, by) => {
      element.scrollTop += by
    }, pan),
  )
  expect(panned, 'the view stays where the person panned it, rather than scrolled back').toBeCloseTo(still + pan, 0)
})

test('panning while the new scope is laid out keeps the pan', async ({page}, info) => {
  test.skip(info.project.name !== 'chromium-desktop', 'Reads one desktop browser.')
  const landing = async (during?: () => Promise<void>) => {
    const stage = await open(page)
    const cdp = await page.context().newCDPSession(page)
    // Slowed, so All takes a while to lay out.
    await cdp.send('Emulation.setCPUThrottlingRate', {rate: slowCpu})
    await stage.filter(all)
    await expect(scroll(page)).toHaveAttribute('aria-busy', 'true')
    await during?.()
    await expect(scroll(page)).not.toHaveAttribute('aria-busy', 'true')
    await rested(page)
    await cdp.send('Emulation.setCPUThrottlingRate', {rate: 1})
    return scroll(page).evaluate(element => element.scrollTop)
  }
  const still = await landing()
  const panned = await landing(() =>
    scroll(page).evaluate((element, by) => {
      element.scrollTop += by
    }, pan),
  )
  expect(panned, 'the view lands where the person panned it, rather than where it was as the switch began').toBeCloseTo(still + pan, 0)
})

test('switching back before a scope switch lands moves the workflow back, nothing jumping', async ({page}, info) => {
  test.skip(info.project.name !== 'chromium-desktop', 'Reads one desktop browser.')
  const stage = await open(page)
  const cdp = await page.context().newCDPSession(page)
  await cdp.send('Emulation.setCPUThrottlingRate', {rate: slowCpu})
  const resting = await cards(page)
  await stage.measure('motionStart')
  await stage.filter(all)
  // Under way: All laid out and its move drawing the cards somewhere new, so the switch back interrupts a move.
  await expect.poll(() => cards(page), {intervals: [16]}).not.toBe(resting)
  await expect(scroll(page)).not.toHaveAttribute('aria-busy', 'true')
  await stage.filter(changes)
  await expect(scroll(page)).not.toHaveAttribute('aria-busy', 'true')
  await rested(page)
  const {frames} = await stage.measure<{frames: {ms: number; items: Record<string, [number, number, number, number]>}[]}>('motionRead')
  // However far apart a slow machine draws the frames, each card and arrow only nears where it rests once it is at its
  // farthest from there: the switch back moves it straight back.
  const turned: string[] = []
  for (const [item, [restX, restY]] of Object.entries(frames.at(-1)?.items ?? {})) {
    const away = frames.flatMap(frame => {
      const at = frame.items[item]
      return at ? [{ms: frame.ms, distance: Math.hypot(at[0] - restX, at[1] - restY)}] : []
    })
    const farthest = away.reduce((best, each, index) => (each.distance > (away[best]?.distance ?? 0) ? index : best), 0)
    const back = away.slice(farthest).find((each, index, after) => each.distance > (after[index - 1]?.distance ?? Infinity) + backtrack)
    if (back) turned.push(`${item} at ${Math.round(back.ms)} ms`)
  }
  expect(turned, 'moved away from where it rests after heading there').toEqual([])
  const farthest = Math.max(
    ...Object.entries(frames.at(-1)?.items ?? {}).flatMap(([item, [restX, restY]]) =>
      frames.flatMap(frame => {
        const at = frame.items[item]
        return at ? [Math.hypot(at[0] - restX, at[1] - restY)] : []
      }),
    ),
  )
  expect(farthest, 'the recording holds a move, out and back').toBeGreaterThan(movedPx)
})

test("while a new scope is laid out, the old scope's cards stay drawn", async ({page}, info) => {
  test.skip(info.project.name !== 'chromium-desktop', 'Reads one desktop browser.')
  const stage = await openStage(page, harnessInspector(), {
    scenario,
    width: 1280,
    height: 800,
    comparisonMode: 'diff',
    filter: all,
    progress: 1,
  })
  const unplaced = () =>
    scroll(page).evaluate(
      scroller => [...scroller.querySelectorAll('[data-gha-node]')].filter(node => getComputedStyle(node).visibility === 'hidden').length,
    )
  // In All, every card it draws placed, however the stage opened.
  await stage.filter(all)
  await expect(scroll(page)).not.toHaveAttribute('aria-busy', 'true')
  await expect.poll(unplaced).toBe(0)
  await rested(page)
  // Every frame from here: whether the stage is busy laying out the new scope, and the cards drawn.
  await scroll(page).evaluate(scroller => {
    const drawn = () =>
      [...scroller.querySelectorAll<HTMLElement>('[data-gha-node]')]
        .filter(node => getComputedStyle(node).visibility !== 'hidden')
        .map(node => node.dataset.ghaNode ?? '')
        .toSorted((a, b) => a.localeCompare(b))
    const before = drawn()
    const busy: string[][] = []
    globalThis.cardsAcrossSwitch = new Promise(resolve => {
      const sample = () => {
        if (scroller.getAttribute('aria-busy') === 'true') busy.push(drawn())
        else if (busy.length) {
          resolve({before, busy})
          return
        }
        requestAnimationFrame(sample)
      }
      requestAnimationFrame(sample)
    })
  })
  // Slowed, so the Changes scope takes a while to lay out.
  const cdp = await page.context().newCDPSession(page)
  await cdp.send('Emulation.setCPUThrottlingRate', {rate: slowCpu})
  await stage.filter(changes)
  const sampled = await scroll(page).evaluate(() => globalThis.cardsAcrossSwitch)
  if (!sampled) throw new Error('No cards were sampled')
  const {before, busy} = sampled
  // The cards drawn once the move has landed: those only All drew fade out as it goes.
  await rested(page)
  const after = await scroll(page).evaluate(scroller =>
    [...scroller.querySelectorAll<HTMLElement>('[data-gha-node]')]
      .filter(node => getComputedStyle(node).visibility !== 'hidden')
      .map(node => node.dataset.ghaNode ?? ''),
  )
  expect(busy.length, 'the Changes scope took frames to lay out').toBeGreaterThan(0)
  expect(before.filter(id => !after.includes(id)).length, 'All draws cards the Changes scope does not').toBeGreaterThan(0)
  for (const shown of busy) expect(shown, 'every card All drew, until the Changes scope is laid out').toEqual(before)
})

test('a kept card whose face changes between the scopes keeps its centre where it was', async ({page}, info) => {
  test.skip(info.project.name !== 'chromium-desktop', 'Reads one desktop browser.')
  // In the Changes scope the test job notes needs it doesn't show; All draws them, so the card is shorter there. It is
  // the card that shows most of itself, the one the view keeps.
  const stage = await openStage(page, harnessInspector(), {
    scenario: 'github-actions/pipeline',
    width: 1280,
    height: 800,
    comparisonMode: 'diff',
    filter: changes,
    progress: 1,
  })
  await rested(page)
  const card = page.frameLocator('#stage-frame iframe').locator('[data-gha-node="job:test"]')
  const centre = () =>
    card.evaluate(node => {
      const box = node.getBoundingClientRect()
      return {x: box.x + box.width / 2, y: box.y + box.height / 2, height: box.height}
    })
  const was = await centre()
  await stage.filter(all)
  await expect(scroll(page)).not.toHaveAttribute('aria-busy', 'true')
  await rested(page)
  const now = await centre()
  expect(now.height, 'the card is shorter in All').toBeLessThan(was.height)
  // Down only: All's workflow fits across the view, so the stage places it across and nothing scrolls that way.
  expect(Math.abs(now.y - was.y), 'its centre is where it was down the view').toBeLessThan(1)
})
