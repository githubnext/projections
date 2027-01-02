import {expect, test} from '@playwright/test'
import {build} from 'vite'
import {fileURLToPath} from 'node:url'
import {defaultThemeTokens} from '@githubnext/projections-renderer-sdk/protocol'

/**
 * No text the kit draws leaves the box that holds it, at any width: every part that draws a value (a card's facts and
 * fields, a value change, chips, a value list, a prose diff), holding a regular expression, a URL, a path, a dotted
 * name or words, is drawn at every width from the narrowest to a wide card, and no line of text shows past its part.
 * A key-value list stacks its values under its keys where it is narrow, and sets them beside their keys where it isn't.
 */
const kit = fileURLToPath(new URL('../', import.meta.url))
/** The narrowest and widest part drawn, and the step between, in pixels. */
const sweep = {from: 60, to: 400, step: 5}

let page: Promise<string> | undefined
/** The containment page: the kit's styles and the default light theme's tokens, and `containment-page.ts` bundled. */
function containmentPage() {
  page ??= (async () => {
    const built = await build({
      root: kit,
      configFile: false,
      logLevel: 'warn',
      define: {'process.env.NODE_ENV': '"production"'},
      build: {
        write: false,
        minify: true,
        cssCodeSplit: false,
        lib: {entry: 'browser/containment-page.ts', formats: ['iife'], name: 'containmentPage', fileName: () => 'containment.js'},
      },
    })
    const chunks = (Array.isArray(built) ? built : [built]).flatMap(result => ('output' in result ? result.output : []))
    const script = chunks.flatMap(chunk => (chunk.type === 'chunk' ? [chunk.code] : [])).join('\n')
    const css = chunks
      .flatMap(chunk => (chunk.type === 'asset' && chunk.fileName.endsWith('.css') ? [String(chunk.source)] : []))
      .join('\n')
    const variables = Object.entries(defaultThemeTokens('light'))
      .map(([name, value]) => `--projections-${name}: ${value};`)
      .join('\n')
    return `<!doctype html><html><head><style>:root{${variables}} ${css}</style></head><body><div id="root"></div><script>${script.replaceAll('</script', '<\\/script')}</script></body></html>`
  })()
  return page
}

test('no text leaves the part that holds it, at any width', async ({page: target}) => {
  test.setTimeout(120_000)
  await target.setContent(await containmentPage())
  await target.evaluate(() => document.fonts.ready)
  for (let width = sweep.from; width <= sweep.to; width += sweep.step) {
    await target.evaluate(shown => globalThis.showContainment(shown), width)
    expect(await target.evaluate(() => globalThis.escapes()), `${width}px`).toEqual([])
  }
})

test('a key-value list stacks its values under its keys where it is narrow, whatever the values', async ({page: target}) => {
  await target.setContent(await containmentPage())
  await target.evaluate(() => document.fonts.ready)
  await target.evaluate(() => globalThis.showContainment(140))
  const narrow = await target.evaluate(() => globalThis.stacked())
  expect(Object.values(narrow).length).toBeGreaterThan(0)
  expect(Object.entries(narrow).filter(([, stacked]) => !stacked)).toEqual([])
  await target.evaluate(() => globalThis.showContainment(400))
  const wide = await target.evaluate(() => globalThis.stacked())
  // Short keys beside values a wide card has room for: side by side, whatever the value is.
  expect(Object.entries(wide).filter(([, stacked]) => stacked)).toEqual([])
})
