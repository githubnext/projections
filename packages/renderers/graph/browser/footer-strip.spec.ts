import {readFileSync} from 'node:fs'
import {expect, test, type Page} from '@playwright/test'
import {harnessInspector, openRenderer, type OpenRequest, type RendererHandle} from '@githubnext/projections-renderer-harness/playwright'
import {openStage} from '@githubnext/projections-renderer-testing/playwright'
import type {Extraction} from '@githubnext/projections-schemas'

/**
 * A graph's footer strip (the focused card's caption, and a pipeline's shared dependencies) floats over the stage's
 * foot, above what the host overlays there: the stage and its dot grid run under both to the frame's bottom edge, the
 * drawing scrolls under them with room to bring its last row clear, a focus never moves it, and the strip's controls
 * still take the pointer while the rest of it lets the pointer through. In a frame of a fixed height, with a host's
 * floating summary bar at its foot (`stage-inset-bottom` and `stage-cover`), as the Inspector viewer and the gallery
 * send.
 */
const frameHeight = 650
/** The band the host keeps at the frame's foot for its floating summary bar, CSS px. */
const insetBottom = 56
/** The summary bar's size, CSS px, and how far it floats above the frame's bottom edge. */
const bar = {width: 400, height: 40, lift: 8}
/** The most times a test zooms in for the drawing to scroll down. */
const maxZoomSteps = 8

const isExtraction = (value: unknown): value is Extraction =>
  typeof value === 'object' && value !== null && 'entities' in value && 'relationships' in value

function fixture(name: string): Extraction {
  const value: unknown = JSON.parse(readFileSync(new URL(`../fixtures/${name}.json`, import.meta.url), 'utf8'))
  if (!isExtraction(value)) throw new Error(`${name} is not an extraction`)
  return value
}

/** The theme tokens a host with a floating summary bar at the frame's foot sends, for a frame `width` wide. */
function summaryBarTokens(width: number): Record<string, string> {
  const x = Math.round((width - bar.width) / 2)
  const y = frameHeight - bar.lift - bar.height
  return {'stage-inset-bottom': `${insetBottom}px`, 'stage-cover': `${x} ${y} ${bar.width} ${bar.height}`}
}

/** The frame's size and the host's tokens for it: the page's width, `frameHeight` tall, under a summary bar. */
function coveredFrame(page: Page) {
  const width = page.viewportSize()?.width ?? 1280
  return {width, height: frameHeight, tokens: summaryBarTokens(width)}
}

async function openCovered(page: Page, request: OpenRequest): Promise<RendererHandle> {
  return openRenderer(page, {...request, ...coveredFrame(page)})
}

/** The frame's height, the scroller's and strip's boxes, and the lowest card's bottom edge, in the frame. */
function measure(renderer: RendererHandle) {
  return renderer.frame.locator('.pk').evaluate(root => {
    const box = (selector: string) => {
      const rect = root.querySelector(selector)?.getBoundingClientRect()
      return {top: rect?.top ?? Number.NaN, bottom: rect?.bottom ?? Number.NaN}
    }
    const cards = [...root.querySelectorAll('.graph-node:not(.graph-group) .node-surface')].map(card => card.getBoundingClientRect().bottom)
    const scroller = root.querySelector('.graph-scroll')
    const overflows = scroller !== null && scroller.scrollHeight > scroller.clientHeight + 1
    return {frame: innerHeight, scroller: box('.graph-scroll'), strip: box('.graph-footer'), lowestCard: Math.max(...cards), overflows}
  })
}

/** Where every card is drawn, relative to the drawing, with the drawing's size and scale. */
function layout(renderer: RendererHandle) {
  return renderer.frame.locator('.pk').evaluate(root => {
    const svg = root.querySelector<SVGSVGElement>('svg.graph')
    const origin = svg?.getBoundingClientRect() ?? new DOMRect()
    const round = (values: number[]) => values.map(value => Math.round(value * 100) / 100)
    return {
      drawing: [...round([origin.x, origin.y, origin.width, origin.height]), svg?.dataset.scale],
      cards: Object.fromEntries(
        [...root.querySelectorAll<SVGGElement>('.graph-node[data-entity-id]')].map(node => {
          const box = node.getBoundingClientRect()
          return [node.dataset.entityId ?? '', round([box.x - origin.x, box.y - origin.y, box.width, box.height])]
        }),
      ),
    }
  })
}

// Two graphs that can focus a card, so they keep room for the strip from the start.
const subjects = [
  {
    name: 'dependencies',
    card: 'workspace:@shop/api',
    request: (): OpenRequest => ({renderer: 'dependencies', extraction: fixture('npm-workspace-v2')}),
  },
  {
    name: 'infrastructure',
    card: 'module.database.aws_db_instance.main',
    request: (): OpenRequest => ({renderer: 'infrastructure', before: fixture('terraform-before'), after: fixture('terraform-after')}),
  },
]

for (const subject of subjects) {
  test(`${subject.name}: the stage runs under the focus strip and the host's summary bar to the frame's bottom edge`, async ({page}) => {
    const renderer = await openCovered(page, subject.request())
    await expect(renderer.frame.locator('.graph-footer')).toBeAttached()
    await renderer.measure('settle')
    const measured = await measure(renderer)
    expect(measured.frame).toBe(frameHeight)
    // The scroller, and the dot grid on it, reach the frame's bottom edge: no band of plain stage under the drawing.
    expect(Math.abs(measured.scroller.bottom - measured.frame)).toBeLessThanOrEqual(1)
    expect(await renderer.frame.locator('.graph-scroll').evaluate(scroller => getComputedStyle(scroller).backgroundImage)).toContain(
      'radial-gradient',
    )
    // The strip floats just above the host's band, over the stage.
    expect(Math.abs(measured.strip.bottom - (measured.frame - insetBottom))).toBeLessThanOrEqual(1)
    // Fitted, the drawing keeps clear of the strip; one that opens at the text floor scrolls clear of it (below).
    if (!measured.overflows) expect(measured.lowestCard).toBeLessThanOrEqual(measured.strip.top)
  })

  test(`${subject.name}: zoomed in, the last card scrolls clear of the strip and the host's summary bar`, async ({page}) => {
    const renderer = await openCovered(page, subject.request())
    await renderer.measure('settle')
    // Zoomed in until the drawing is taller than the stage, so that it scrolls down (a wide graph in a narrow frame may
    // reach the most zoom first, still centred clear of both).
    const scroller = renderer.frame.locator('.graph-scroll')
    const scrolls = () => scroller.evaluate(element => element.scrollHeight > element.clientHeight + 1)
    for (let step = 0; step < maxZoomSteps && !(await scrolls()); step++) {
      await renderer.action('zoom-in')
      await renderer.measure('settle')
    }
    expect(Number(await scroller.getAttribute('data-zoom'))).toBeGreaterThan(1)
    await scroller.evaluate(element => {
      element.scrollTop = element.scrollHeight
    })
    await renderer.measure('settle')
    const measured = await measure(renderer)
    expect(measured.lowestCard).toBeLessThanOrEqual(measured.strip.top)
  })

  test(`${subject.name}: focusing a card and clearing the focus never moves the drawing`, async ({page}) => {
    const renderer = await openCovered(page, subject.request())
    const status = renderer.frame.locator('.graph-footer').getByRole('status')
    await expect(status).toHaveText('')
    await renderer.measure('settle')
    const before = await layout(renderer)
    expect(Object.keys(before.cards).length).toBeGreaterThan(3)
    // Dispatched, so that the test itself doesn't scroll the card into view.
    await renderer.frame.locator(`.graph-node[data-entity-id="${subject.card}"]`).dispatchEvent('click')
    await expect(status).not.toHaveText('')
    await renderer.measure('settle')
    expect(await layout(renderer)).toEqual(before)
    await renderer.select(null)
    await expect(status).toHaveText('')
    await renderer.measure('settle')
    expect(await layout(renderer)).toEqual(before)
  })
}

test("a pipeline's shared dependencies button takes the pointer over the drawing; the rest of the strip lets it through", async ({
  page,
}) => {
  // A release workflow's shared prerequisites join at one point: the strip offers them, with nothing focused.
  const renderer = await openStage(page, harnessInspector(), {scenario: 'graph/release-workflow', ...coveredFrame(page)})
  const button = renderer.frame.locator('.graph-footer .shared-routes > button')
  await expect(button).toHaveText(/^Inspect \d+ shared dependencies$/u)
  await renderer.measure('settle')
  const measured = await measure(renderer)
  expect(Math.abs(measured.scroller.bottom - measured.frame)).toBeLessThanOrEqual(1)
  expect(Math.abs(measured.strip.bottom - (measured.frame - insetBottom))).toBeLessThanOrEqual(1)
  // What the pointer reaches at the button's middle, and at the strip's start, beside its empty caption.
  const hits = await renderer.frame.locator('.graph-footer').evaluate(strip => {
    const target = strip.querySelector('.shared-routes > button')?.getBoundingClientRect() ?? new DOMRect()
    const own = strip.getBoundingClientRect()
    const at = (x: number, y: number) => strip.ownerDocument.elementFromPoint(x, y)
    return {
      button: at(target.x + target.width / 2, target.y + target.height / 2)?.closest('.shared-routes > button') !== null,
      throughCaption: at(own.left + 4, own.top + own.height / 2)?.closest('.graph-footer') === null,
    }
  })
  expect(hits).toEqual({button: true, throughCaption: true})
  await button.click()
  await expect(button).toHaveAttribute('aria-expanded', 'true')
  const list = renderer.frame.getByRole('list', {name: 'Shared dependencies'})
  await expect(list).toBeVisible()
  await list.getByRole('button').first().click()
  await expect(list).toHaveCount(0)
  await expect.poll(async () => (await renderer.state()).selections.length).toBeGreaterThan(0)
})
