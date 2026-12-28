import {readFileSync} from 'node:fs'
import {expect, test, type Page} from '@playwright/test'
import type {OpeningMeasurement} from '@githubnext/projections-renderer-testing'

/**
 * What `opens-at-start` reads (probe call `opening`) in third-party documents that use no kit: the changed entities in
 * view, cut by every box round them that clips or scrolls its overflow as well as by the viewport, and the scroll
 * containers scrolled away from their start.
 */
const origin = 'http://opening.test'
const probe = () => readFileSync(new URL('../../testing/dist/probe.js', import.meta.url), 'utf8')
const frame = {width: 800, height: 650}

/** A document with `body`, the check probe connected, and `window.probe` to call it. */
function page(body: string): string {
  return `<!doctype html><html><head><meta charset="utf-8"><style>
    html, body { margin: 0; }
    body { font: 14px/20px sans-serif; }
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

async function measure(target: Page, body: string, before?: string): Promise<OpeningMeasurement> {
  test.skip(test.info().project.name !== 'chromium-desktop', 'A layout of plain HTML; one engine measures it.')
  await target.setViewportSize(frame)
  await target.route(`${origin}/**`, route => {
    const {pathname} = new URL(route.request().url())
    if (pathname === '/probe.js') return route.fulfill({contentType: 'text/javascript', body: probe()})
    return route.fulfill({contentType: 'text/html', body: page(body)})
  })
  await target.goto(`${origin}/`)
  await expect(target.locator('html')).toHaveAttribute('data-ready', 'true')
  if (before) await target.evaluate(before)
  return target.evaluate(() => globalThis.probe<OpeningMeasurement>('opening'))
}

/** A 100px panel that scrolls, holding an unchanged row and, 200px down, a changed one. */
const panel = `<div id="panel" style="height: 100px; overflow: auto">
  <div data-entity-id="a" style="height: 200px">a</div>
  <div data-entity-id="b" data-change="modified" style="height: 30px">b</div>
</div>`

test('a change a scrolling panel clips is out of view, though the viewport holds it', async ({page: target}) => {
  const measured = await measure(target, panel)
  expect(measured.changes).toEqual({count: 1, inView: 0})
  expect(measured.scrolled).toEqual([])
})

test('a panel scrolled to its change shows it, and is scrolled away from its start', async ({page: target}) => {
  const measured = await measure(target, panel, "document.getElementById('panel').scrollTop = 180")
  expect(measured.changes).toEqual({count: 1, inView: 1})
  expect(measured.scrolled).toEqual([expect.stringMatching(/scrolled to \[0, 1\d\d\]$/u)])
})

test('a change below the viewport is out of view; scrolled to, it shows', async ({page: target}) => {
  const tall = `<div data-entity-id="a" style="height: 900px">a</div><div data-entity-id="b" data-change="added">b</div>`
  expect((await measure(target, tall)).changes).toEqual({count: 1, inView: 0})
  const scrolled = await measure(target, tall, 'document.scrollingElement.scrollTop = 400')
  expect(scrolled.changes).toEqual({count: 1, inView: 1})
  expect(scrolled.scroll.top, 'the page scrolled down').toBeGreaterThan(0)
})
