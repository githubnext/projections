import {expect, test} from '@playwright/test'
import {build} from 'vite'
import {fileURLToPath} from 'node:url'

/**
 * A picture laid out for each scope in the background (`useLaidOutScope`) whose layout is made afresh in every render
 * draws each one as it arrives, and keeps the last drawn while a new scope is laid out, without rendering again and again.
 */
const kit = fileURLToPath(new URL('../', import.meta.url))

let built: Promise<string> | undefined
/** The page: `scope-layout-page.ts` bundled. */
function layoutPage() {
  built ??= (async () => {
    const output = await build({
      root: kit,
      configFile: false,
      logLevel: 'warn',
      define: {'process.env.NODE_ENV': '"production"'},
      build: {
        write: false,
        minify: true,
        lib: {entry: 'browser/scope-layout-page.ts', formats: ['iife'], name: 'scopeLayoutPage', fileName: () => 'layout.js'},
      },
    })
    const chunks = (Array.isArray(output) ? output : [output]).flatMap(result => ('output' in result ? result.output : []))
    const script = chunks.flatMap(chunk => (chunk.type === 'chunk' ? [chunk.code] : [])).join('\n')
    return `<!doctype html><html><body style="margin:0"><div id="root"></div><script>${script.replaceAll('</script', '<\\/script')}</script></body></html>`
  })()
  return built
}

test('a layout made afresh in every render is drawn as it arrives, and the last one while a new scope is laid out', async ({page}) => {
  const errors: string[] = []
  page.on('pageerror', error => errors.push(error.message))
  await page.setContent(await layoutPage())
  const drawn = page.locator('#drawn')
  await expect(drawn).toHaveText('first')
  // The same scope laid out again: a new layout object, as every render makes one.
  await page.evaluate(() => globalThis.scopeLayout.render({scope: 'all', label: 'again'}))
  await expect(drawn).toHaveText('again')
  // A switch: the last layout stays drawn, busy, until the new scope's arrives.
  await page.evaluate(() => globalThis.scopeLayout.render({scope: 'changes', label: undefined}))
  await expect(drawn).toHaveText('again')
  await expect(drawn).toHaveAttribute('data-switching', 'true')
  await page.evaluate(() => globalThis.scopeLayout.render({scope: 'changes', label: 'changes'}))
  await expect(drawn).toHaveText('changes')
  await expect(drawn).toHaveAttribute('data-switching', 'false')
  expect(errors).toEqual([])
})
