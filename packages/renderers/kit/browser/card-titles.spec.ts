import {expect, test} from '@playwright/test'
import {build} from 'vite'
import {fileURLToPath} from 'node:url'
import {defaultThemeTokens} from '@githubnext/projections-renderer-sdk/protocol'

/**
 * A card named by a change (`ValueChange` as an `EntityCard`'s label) holds its pills in its title, however many lines
 * they wrap onto: in code and in words, stacked and inline, the title's box holds every pill, and its identifier and
 * fields start below the last.
 */
const kit = fileURLToPath(new URL('../', import.meta.url))

let page: Promise<string> | undefined
/** The card title page: the kit's styles and the default light theme's tokens, and `card-title-page.ts` bundled. */
function titlePage() {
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
        lib: {entry: 'browser/card-title-page.ts', formats: ['iife'], name: 'cardTitlePage', fileName: () => 'titles.js'},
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

/** Sub-pixel slack: a pill's edge may land a fraction of a pixel past its title's where the browser rounds them apart. */
const slack = 0.5

for (const width of [1280, 390]) {
  test(`a card's title holds its change's pills, wrapped or not, above its identifier and fields (${width}px)`, async ({page: target}) => {
    await target.setViewportSize({width, height: 900})
    await target.setContent(await titlePage())
    await target.evaluate(frame => globalThis.showTitles(frame), width)
    const cards = await target.evaluate(() => globalThis.titleBoxes())
    expect(cards.map(card => card.id)).toEqual(['code-inline', 'code-stacked', 'text-inline', 'code-short', 'code-wrapped', 'code-plain'])
    const height = (box: {top: number; bottom: number}) => box.bottom - box.top
    if (width === 1280) {
      // The route wraps on a card of the grid's width: each of its pills is taller than one line.
      const [wrapping] = cards.find(card => card.id === 'code-inline')?.pills ?? []
      const [short] = cards.find(card => card.id === 'code-short')?.pills ?? []
      expect(wrapping && short && height(wrapping) > 1.5 * height(short), 'the route wraps').toBe(true)
    }
    // A name in code that is no change is still trimmed to its capitals, where the browser trims.
    const plain = cards.find(card => card.id === 'code-plain')
    expect(['trim-both', ''], 'a plain code name keeps its trim').toContain(plain?.trim)
    for (const card of cards.filter(drawn => drawn.pills.length > 0)) {
      const lowest = Math.max(...card.pills.map(pill => pill.bottom))
      expect(lowest, `${card.id}: the title's box holds its pills`).toBeLessThanOrEqual(card.title.bottom + slack)
      for (const box of card.below) {
        expect(box.top, `${card.id}: "${box.text}" starts below the title's pills`).toBeGreaterThanOrEqual(lowest - slack)
      }
    }
  })
}
