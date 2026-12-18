import {readFileSync} from 'node:fs'
import {expect, test, type Page} from '@playwright/test'

/**
 * What the probe call `hostSelected` waits for, in a document that plays both host and renderer: the host's `select`
 * reaching it, then, where the renderer says what it shows selected (`data-projections-selection`), the renderer
 * drawing it, however late its render lands after the SDK's reveal.
 */
const origin = 'http://host-selected.test'
const probe = () => readFileSync(new URL('../../testing/dist/probe.js', import.meta.url), 'utf8')
/** How late the page's renderer draws a selection after it arrives, ms: past the frames that follow it. */
const lateRender = 120

/**
 * A document with the probe connected (`window.probe`) whose renderer draws a selection: `lateRender` ms after it arrives
 * when it `reports` what it shows, else only once the test calls `window.release`.
 */
function page(reports: boolean): string {
  return `<!doctype html><html><body><div id="root"${reports ? ' data-projections-selection=""' : ''}></div><script type="module">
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
    window.drawn = null
    const draw = id => {
      window.drawn = id
      if (${reports}) document.getElementById('root').setAttribute('data-projections-selection', id ?? '')
    }
    // A renderer that reports draws late; one that doesn't draws only when the test releases it, after the probe answers.
    let held = null
    window.release = () => held?.()
    addEventListener('message', ({data}) => {
      if (data?.projections !== 0 || data.type !== 'select') return
      if (${reports}) setTimeout(() => draw(data.id), ${lateRender})
      else held = () => draw(data.id)
    })
    document.documentElement.dataset.ready = 'true'
  </script></body></html>`
}

declare global {
  var probe: <T = unknown>(call: string, args?: unknown) => Promise<T>
  var drawn: string | null
  var release: () => void
}

async function open(target: Page, reports: boolean): Promise<void> {
  test.skip(test.info().project.name !== 'chromium-desktop', 'The probe in a plain document; one engine runs it.')
  await target.route(`${origin}/**`, route => {
    const {pathname} = new URL(route.request().url())
    if (pathname === '/probe.js') return route.fulfill({contentType: 'text/javascript', body: probe()})
    return route.fulfill({contentType: 'text/html', body: page(reports)})
  })
  await target.goto(`${origin}/`)
  await expect(target.locator('html')).toHaveAttribute('data-ready', 'true')
}

/** Selects `id` as the host does, asking the probe to wait for it first: the call can come before the selection. */
function selectAndWait(target: Page, id: string) {
  return target.evaluate(async selection => {
    const waited = globalThis.probe('hostSelected', selection)
    postMessage({projections: 0, channel: 'test', type: 'select', id: selection}, '*')
    await waited
    return globalThis.drawn
  }, id)
}

test('a selection the renderer draws late is waited for', async ({page: target}) => {
  await open(target, true)
  expect(await selectAndWait(target, 'a'), 'the renderer had drawn it when the call answered').toBe('a')
})

test('a renderer that never says what it shows is waited for only until the selection arrives', async ({page: target}) => {
  await open(target, false)
  expect(await selectAndWait(target, 'a'), 'answered before the renderer drew it').toBeNull()
  await target.evaluate(() => globalThis.release())
  expect(await target.evaluate(() => globalThis.drawn)).toBe('a')
})

test('a later call supersedes one still waiting', async ({page: target}) => {
  await open(target, true)
  const first = await target.evaluate(async () => {
    const waiting = globalThis.probe('hostSelected', 'never').then(
      () => 'answered',
      (error: unknown) => (error instanceof Error ? error.message : String(error)),
    )
    await globalThis.probe('hostSelected', null)
    return waiting
  })
  expect(first).toContain('superseded')
})
