import {expect, test} from '@playwright/test'
import {build} from 'vite'
import {fileURLToPath} from 'node:url'
import {defaultThemeTokens} from '@githubnext/projections-renderer-sdk/protocol'

/**
 * A chip's plain-string label is data text (`chipLabel`): in a card's field too narrow for it, it wraps only between
 * its words and identifier separators, never inside a word, as `ChangePills` and a code `ValueList` of chips draw it,
 * measured by the host's text-breaks check.
 */
const kit = fileURLToPath(new URL('../', import.meta.url))

let page: Promise<string> | undefined
/** The chip label page: the kit's styles and the default light theme's tokens, and `chip-label-page.ts` bundled. */
function chipLabelPage() {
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
        lib: {entry: 'browser/chip-label-page.ts', formats: ['iife'], name: 'chipLabelPage', fileName: () => 'chip-labels.js'},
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

test('chip labels that are identifiers break only between their words, at any width', async ({page: target}) => {
  await target.setContent(await chipLabelPage())
  await target.evaluate(() => document.fonts.ready)
  for (let width = 180; width <= 420; width += 6) {
    await target.evaluate(shown => globalThis.showChipLabels(shown), width)
    expect(await target.evaluate(() => globalThis.textBreaks()), `${width}px`).toEqual([])
  }
  // Narrow, the long names wrap: the check has lines to read.
  await target.evaluate(() => globalThis.showChipLabels(180))
  const tall = await target.locator('.pk-chip-label').evaluateAll(labels =>
    labels.some(label => {
      const range = document.createRange()
      range.selectNodeContents(label)
      return new Set([...range.getClientRects()].filter(box => box.width > 0).map(box => Math.round(box.top))).size > 1
    }),
  )
  expect(tall).toBe(true)
})
