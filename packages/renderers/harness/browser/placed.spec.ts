import {expect, test} from '@playwright/test'
import {fileURLToPath} from 'node:url'
import type {EntitySample} from '@githubnext/projections-renderer-testing/playwright'

/**
 * The probe records where each entity sits in what scrolls around it (`placed`), so `stable-layout` tells a box that
 * highlighting scrolled into view from one that status moved: scrolling a nested container and the document changes an
 * entity's box in the viewport, never its `placed`. On a page of its own, so nothing but the scroll moves it.
 */
const probeScript = fileURLToPath(new URL('../../testing/dist/probe.js', import.meta.url))

test('an entity keeps its placed corner however the containers around it scroll', async ({page}, testInfo) => {
  test.skip(testInfo.project.name !== 'chromium-desktop', 'The probe reads the DOM, the same in every engine.')
  await page.setContent(`<!doctype html><html><body style="margin: 0; height: 3000px">
    <div id="scroller" style="margin: 12px; height: 120px; overflow: auto">
      <div style="position: relative; height: 4000px">
        <div data-entity-id="probe:near" style="position: absolute; top: 10px; left: 5px; width: 50px; height: 20px">near</div>
        <div data-entity-id="probe:far" style="position: absolute; top: 1800px; left: 5px; width: 50px; height: 20px">far</div>
      </div>
    </div></body></html>`)
  await page.addScriptTag({path: probeScript})
  // The probe answers its parent: a top-level page is its own.
  const sample = async () => {
    const samples = await page.evaluate(
      () =>
        new Promise<EntitySample[]>((resolve, reject) => {
          const channel = new MessageChannel()
          channel.port1.addEventListener('message', ({data}: MessageEvent<{id: number; result?: EntitySample[]; error?: string}>) => {
            if (data.id !== 1) return
            if (data.error) reject(new Error(data.error))
            else resolve(data.result ?? [])
          })
          channel.port1.start()
          window.postMessage({projectionsProbe: 0, type: 'connect'}, '*', [channel.port2])
          channel.port1.postMessage({id: 1, call: 'samples'})
        }),
    )
    return new Map(samples.map(item => [item.id, item]))
  }
  const before = await sample()
  await page.evaluate(() => {
    document.getElementById('scroller')?.scrollTo(0, 1795)
    window.scrollBy(0, 37)
  })
  const after = await sample()
  for (const id of ['probe:near', 'probe:far']) {
    expect(before.get(id)?.placed, id).toBeDefined()
    expect(after.get(id)?.box, id).not.toEqual(before.get(id)?.box)
    expect(after.get(id)?.placed, id).toEqual(before.get(id)?.placed)
  }
})
