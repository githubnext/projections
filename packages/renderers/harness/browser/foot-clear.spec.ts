import {readFileSync} from 'node:fs'
import {expect, test, type Page} from '@playwright/test'
import type {FootClearMeasurement} from '@githubnext/projections-renderer-testing'

/**
 * What `foot-clear` measures (probe call `footClear`) in third-party documents that use no kit: a zoomable canvas with
 * a notice of the renderer's own under it, text a fixed-height box clips, and a content region's padding. The host
 * overlays the bottom 56px of a 650px frame (`stage-inset-bottom`).
 */
const origin = 'http://foot-clear.test'
const probe = () => readFileSync(new URL('../../testing/dist/probe.js', import.meta.url), 'utf8')
const frame = {width: 800, height: 650}
const line = 594

/** A document with `body` under the host's foot band, the check probe connected, and `window.probe` to call it. */
function page(body: string): string {
  return `<!doctype html><html><head><meta charset="utf-8"><style>
    :root { --projections-stage-inset-bottom: 56px; }
    html, body { margin: 0; height: 100%; }
    body { display: flex; flex-direction: column; font: 14px/20px sans-serif; }
  </style></head><body>${body}<script type="module">
    await import('/probe.js')
    const channel = new MessageChannel()
    const pending = new Map()
    let next = 1
    channel.port1.onmessage = ({data}) => pending.get(data.id)?.(data)
    postMessage({projectionsProbe: 0, type: 'connect'}, '*', [channel.port2])
    window.probe = (call, args) =>
      new Promise((resolve, reject) => {
        const id = next++
        pending.set(id, data => (data.error ? reject(new Error(data.error)) : resolve(data.result)))
        channel.port1.postMessage({id, call, args})
      })
    document.documentElement.dataset.ready = 'true'
  </script></body></html>`
}

declare global {
  var probe: <T = unknown>(call: string, args?: unknown) => Promise<T>
}

async function measure(target: Page, body: string): Promise<FootClearMeasurement> {
  test.skip(test.info().project.name !== 'chromium-desktop', 'A layout of plain HTML; one engine measures it.')
  await target.setViewportSize(frame)
  await target.route(`${origin}/**`, route => {
    const {pathname} = new URL(route.request().url())
    if (pathname === '/probe.js') return route.fulfill({contentType: 'text/javascript', body: probe()})
    return route.fulfill({contentType: 'text/html', body: page(body)})
  })
  await target.goto(`${origin}/`)
  await expect(target.locator('html')).toHaveAttribute('data-ready', 'true')
  return target.evaluate(() => globalThis.probe<FootClearMeasurement>('footClear'))
}

test('a notice beside a zoomable canvas counts, though the drawing clears the foot', async ({page: target}) => {
  const measured = await measure(
    target,
    `<div data-zoom="1" style="flex: 1; min-height: 0; overflow: auto">
       <div data-entity-id="a" style="height: 100px; margin: 20px; border: 1px solid">a</div>
     </div>
     <p class="notice" style="margin: 0; height: 60px">Showing 3 of 4 entities</p>`,
  )
  expect(measured.inset).toBe(56)
  expect(measured.line).toBe(line)
  expect(measured.fitted).toContain('div')
  expect(measured.lowest?.element).toContain('p.notice')
  expect(measured.lowest?.bottom).toBeGreaterThan(line)
})

test('text a fixed-height box clips counts only as far as the box', async ({page: target}) => {
  const measured = await measure(
    target,
    `<div style="height: 560px"></div>
     <div class="clip" style="height: 20px; overflow: hidden">one<br>two<br>three<br>four</div>`,
  )
  // Its first line ends inside the box (at 560 + its glyphs' height); the rest are cut off at 580 or hidden below it.
  expect(measured.lowest?.bottom).toBeGreaterThan(560)
  expect(measured.lowest?.bottom).toBeLessThanOrEqual(580)
})

test("a content region counts to its content box, not through the stage's padding", async ({page: target}) => {
  const measured = await measure(
    target,
    `<div data-projections-content style="box-sizing: border-box; min-height: 100%; padding: 12px 12px 56px">
       <div style="height: 500px"></div>
     </div>`,
  )
  expect(measured.lowest?.bottom).toBe(line)
})
