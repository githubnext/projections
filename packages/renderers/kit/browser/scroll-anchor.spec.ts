import {expect, test, type Page} from '@playwright/test'
import {build} from 'vite'
import {fileURLToPath} from 'node:url'

/**
 * A view that keeps its opening (`useScrollAnchor`) leaves where the host scrolled it, whatever renders after: a
 * selection from the host is revealed in the animation frame after it arrives, and the renderer's own render for that
 * selection can land either side of it. Landing after, it placed the view at its opening again, over the reveal: the
 * item was left under the stage's foot now and then (`foot-clear` on github-actions/release).
 */
const kit = fileURLToPath(new URL('../', import.meta.url))

let built: Promise<string> | undefined
/** The page: `scroll-anchor-page.ts` bundled. */
function anchorPage() {
  built ??= (async () => {
    const output = await build({
      root: kit,
      configFile: false,
      logLevel: 'warn',
      define: {'process.env.NODE_ENV': '"production"'},
      build: {
        write: false,
        minify: true,
        lib: {entry: 'browser/scroll-anchor-page.ts', formats: ['iife'], name: 'scrollAnchorPage', fileName: () => 'anchor.js'},
      },
    })
    const chunks = (Array.isArray(output) ? output : [output]).flatMap(result => ('output' in result ? result.output : []))
    const script = chunks.flatMap(chunk => (chunk.type === 'chunk' ? [chunk.code] : [])).join('\n')
    return `<!doctype html><html><body style="margin:0"><div id="root"></div><script>${script.replaceAll('</script', '<\\/script')}</script></body></html>`
  })()
  return built
}

/** The view's scroll offset after an animation frame, in which the SDK reveals what the host selected. */
async function afterFrame(page: Page): Promise<number> {
  return page.evaluate(async () => {
    await new Promise(resolve => {
      requestAnimationFrame(resolve)
    })
    return document.getElementById('scroller')?.scrollTop ?? Number.NaN
  })
}

/** Within the pixel an engine rounds a scroll offset to at its device scale (WebKit at 3×). */
function expectAt(top: number, expected: number, message?: string) {
  expect(Math.abs(top - expected), `${message ?? 'scrolled'}: ${top}px, not ${expected}px`).toBeLessThanOrEqual(1)
}

test.beforeEach(async ({page}) => {
  await page.setContent(await anchorPage())
})

test('a selection the host revealed stays in view when the renderer renders after the reveal', async ({page}) => {
  expect(await afterFrame(page), 'the view opens at its top').toBe(0)
  await page.evaluate(() => globalThis.scrollAnchor.send({type: 'select', id: 'item'}))
  // The item, 1000–1040 px, centred in the 300 px view.
  const revealed = 1020 - 150
  expectAt(await afterFrame(page), revealed, 'revealed')
  await page.evaluate(() => globalThis.scrollAnchor.render())
  expectAt(await afterFrame(page), revealed, 'the render keeps the view where the host left it')
  await page.evaluate(() => globalThis.scrollAnchor.send({type: 'select', id: null}))
  await page.evaluate(() => globalThis.scrollAnchor.render())
  expectAt(await afterFrame(page), revealed, 'clearing the selection leaves the view there too')
})

test("the host's scroll, mirroring another pane, stays when the renderer renders", async ({page}) => {
  await afterFrame(page)
  await page.evaluate(() => globalThis.scrollAnchor.send({type: 'scroll', key: 'view', x: 0, y: 400}))
  await page.evaluate(() => globalThis.scrollAnchor.render())
  expectAt(await afterFrame(page), 400)
})
