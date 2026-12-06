import {expect, test} from '@playwright/test'
import {build} from 'vite'
import {fileURLToPath} from 'node:url'
import {defaultThemeTokens} from '@githubnext/projections-renderer-sdk/protocol'

/**
 * A chart's resources as a renderer draws them with the kit: a selectable group for the chart holding one for each of
 * its components, then cards of resources with long code names and changed settings. The SDK's rings and the renderer
 * checks' measures run on the page.
 */
const kit = fileURLToPath(new URL('../', import.meta.url))

let page: Promise<string> | undefined
/** The chart page: the kit's styles and the default light theme's tokens, and `chart-page.ts` bundled. */
function chartPage() {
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
        lib: {entry: 'browser/chart-page.ts', formats: ['iife'], name: 'chartPage', fileName: () => 'chart.js'},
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
    return `<!doctype html><html><head><meta name="viewport" content="width=device-width"><style>:root{${variables}} ${css}</style></head><body><div id="root"></div><script>${script.replaceAll('</script', '<\\/script')}</script></body></html>`
  })()
  return page
}

test('a group nested in a selectable group keeps the outer ring whole', async ({page: target}) => {
  await target.setContent(await chartPage())
  await target.evaluate(() => globalThis.showChart(720))
  for (const state of ['hover', 'selected'] as const) {
    for (const id of ['chart:alerts', 'component:alerts/tests']) {
      expect(
        await target.evaluate(([unit, ringState]) => globalThis.ring(unit, ringState), [id, state] as const),
        `${id} (${state})`,
      ).toEqual([])
    }
  }
})

for (const width of [720, 390, 300]) {
  test(`a card's code title, a changed code value and list items break only between words (${width}px)`, async ({page: target}) => {
    await target.setContent(await chartPage())
    await target.evaluate(shown => globalThis.showChart(shown), width)
    await expect(target.locator('[data-entity-id="resource:webhook"]')).toBeVisible()
    expect(await target.evaluate(() => globalThis.textBreaks())).toEqual([])
    // A list's separators stay with the values before them.
    await expect(target.locator('.pk-value-separator').first()).toBeAttached()
    expect(await target.evaluate(() => globalThis.loneSeparators())).toEqual([])
    // A segment set whole stays on the text's baseline and takes the strike through it.
    expect(await target.evaluate(() => globalThis.offSegments())).toEqual([])
  })
}
