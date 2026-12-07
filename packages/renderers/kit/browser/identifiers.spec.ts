import {expect, test} from '@playwright/test'
import {build} from 'vite'
import {fileURLToPath} from 'node:url'
import {defaultThemeTokens} from '@githubnext/projections-renderer-sdk/protocol'

/**
 * Flag names drawn with the kit's `Identifier` in a narrow card's relationship rows, however the row lays them out:
 * every segment of a name shows (a long one cut with an ellipsis, never hidden), and no glyphs are drawn over others.
 */
const kit = fileURLToPath(new URL('../', import.meta.url))

let page: Promise<string> | undefined
function identifierPage() {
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
        lib: {entry: 'browser/identifier-page.ts', formats: ['iife'], name: 'identifierPage', fileName: () => 'identifiers.js'},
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

const names = [
  '--subscription',
  '--accept-cascading-deletion-of-private-forks',
  '--OrderFulfillmentCoordinatorService',
  'implementation',
  'Www-Authenticate',
]

for (const width of [140, 160, 240]) {
  test(`flag names in a ${width}px card show every segment, on lines that never overlap`, async ({page: target}) => {
    await target.setContent(await identifierPage())
    await target.evaluate(([shown, size]) => globalThis.showIdentifiers(shown, size), [names, width] as const)
    await target.evaluate(() => document.fonts.ready)
    const problems = await target.evaluate(() => {
      const found: string[] = []
      for (const item of document.querySelectorAll('[data-entity-id]')) {
        const id = item.getAttribute('data-entity-id')
        const name = item.querySelector('[data-projections-identifier]')
        if (!name) continue
        // Each segment cut short is drawn: a box at least its glyphs tall, not one that hides them.
        for (const segment of name.querySelectorAll<HTMLElement>('.pk-unbreakable')) {
          const range = document.createRange()
          range.selectNodeContents(segment)
          const glyphs = range.getBoundingClientRect()
          const box = segment.getBoundingClientRect()
          if (box.height < glyphs.height - 1 || box.width < 1) {
            found.push(`${id}: "${segment.textContent}" is hidden in a box ${box.width}×${box.height} for glyphs ${glyphs.height} tall`)
          }
        }
        // No two of its glyph runs are drawn over each other: a name that wraps sets each line under the last.
        // One run per text node and line: a segment cut with an ellipsis reports its whole and its shown width on one
        // line, which is one run.
        const runs: DOMRect[] = []
        const walker = document.createTreeWalker(name, NodeFilter.SHOW_TEXT)
        for (let node = walker.nextNode(); node; node = walker.nextNode()) {
          const range = document.createRange()
          range.selectNodeContents(node)
          const lines = new Map<number, DOMRect>()
          for (const rect of range.getClientRects()) {
            if (rect.width > 0.5 && rect.height > 0.5 && !lines.has(Math.round(rect.top))) lines.set(Math.round(rect.top), rect)
          }
          runs.push(...lines.values())
        }
        const overlap = (a: number, b: number, c: number, d: number) => Math.min(b, d) - Math.max(a, c)
        runs.forEach((run, index) => {
          for (const other of runs.slice(index + 1)) {
            if (overlap(run.left, run.right, other.left, other.right) > 2 && overlap(run.top, run.bottom, other.top, other.bottom) > 2) {
              found.push(
                `${id}: glyphs at [${Math.round(run.left)}, ${Math.round(run.top)}] are drawn over glyphs at [${Math.round(other.left)}, ${Math.round(other.top)}]`,
              )
            }
          }
        })
      }
      return found
    })
    expect(problems).toEqual([])
  })
}

test('a changed row that leads its identifier with a muted note centres its capitals as one in words does', async ({page: target}) => {
  await target.setContent(await identifierPage())
  await target.evaluate(() => globalThis.showLeadIns())
  await target.evaluate(() => document.fonts.ready)
  await expect(target.locator('[data-entity-id="calls:meta"]')).toBeVisible()
  expect(await target.evaluate(() => globalThis.offCentre())).toEqual([])
})
