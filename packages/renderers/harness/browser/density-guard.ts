import {writeFileSync} from 'node:fs'
import {pathToFileURL} from 'node:url'
import {expect, test} from '@playwright/test'

/**
 * Chromium 159 and later lay out a frame in a process of its own at its size times the browser's density divided by
 * the page's emulated one, so a renderer frame at 2× in a browser drawing at 1× lays itself out at half its width
 * (microsoft/playwright#44446). Every Chromium launch here is at the density its pages emulate (`chromiumAt` and
 * `atDensity` in the testing package), so the frame lays itself out at its own size. This guard fails when a project or
 * a spec file emulates a density its browser wasn't launched at.
 *
 * The smallest page that shows it: opened from disk, with one sandboxed frame made from a Blob document, which Chromium
 * runs in a process of its own (checked, so a change in Chromium's process model can't make this pass vacuously).
 */
const framed = `<!doctype html><body style="margin:0"><script>
const frame = document.createElement('iframe')
frame.sandbox = 'allow-scripts'
frame.style.cssText = 'display:block;width:100%;height:200px;border:0'
frame.src = URL.createObjectURL(new Blob(['<!doctype html><p>A renderer</p>'], {type: 'text/html'}))
document.body.append(frame)
</script></body>`

/** The guard, at the density the spec file runs its pages at (`density`, for its title). */
export function densityGuard(density: string) {
  test(`${density}: a sandboxed frame in a process of its own lays itself out at its own width`, async ({page, browserName}, info) => {
    const file = info.outputPath('framed.html')
    writeFileSync(file, framed)
    await page.goto(pathToFileURL(file).href)
    await expect.poll(() => page.frames().length).toBe(2)
    if (browserName === 'chromium') {
      const session = await page.context().newCDPSession(page)
      const outOfProcess = async () =>
        (await session.send('Target.getTargets')).targetInfos.some(target => target.type === 'iframe' && target.url.startsWith('blob:'))
      await expect.poll(outOfProcess, 'Chromium runs the frame in a process of its own').toBe(true)
    }
    const frame = page.frames()[1]
    const width = await page.locator('iframe').evaluate(element => element.clientWidth)
    await expect.poll(() => frame?.evaluate(() => innerWidth), `the frame is ${width} CSS px wide`).toBe(width)
  })
}
