import {expect, test} from '@playwright/test'
import {build} from 'vite'
import {fileURLToPath} from 'node:url'
import {defaultThemeTokens} from '@githubnext/projections-renderer-sdk/protocol'
import type {TableMode} from './data-table-page.js'

/**
 * A renderer that draws its items with the kit's `DataTable` in a `Group`, as the kit's guide composes them, passes the
 * label-centring and frame-edges checks by construction: a cell's text, a code column's identifiers and the pills a
 * changed value or a rename shows are centred on their capitals, and the group's edge is drawn as the check allows, in
 * every comparison mode, measured by the checks' own probe.
 */
const kit = fileURLToPath(new URL('../', import.meta.url))
const probeScript = fileURLToPath(new URL('../../testing/dist/probe.js', import.meta.url))

let page: Promise<string> | undefined
/** The data table page: the kit's styles and the default light theme's tokens, and `data-table-page.ts` bundled. */
function tablePage() {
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
        lib: {entry: 'browser/data-table-page.ts', formats: ['iife'], name: 'dataTablePage', fileName: () => 'table.js'},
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

const modes: TableMode[] = [
  {diff: true, progress: 1, emphasis: 1},
  {diff: false, progress: 1, emphasis: 1},
  {diff: false, progress: 0.25, emphasis: 0.5},
  {diff: false, progress: 1, emphasis: 0},
]

test('a DataTable in a Group, and Tags, centre their labels on their capitals, and edges are drawn over corners', async ({
  page: target,
}) => {
  test.setTimeout(120_000)
  await target.setContent(await tablePage())
  await target.addScriptTag({path: probeScript})
  for (const mode of modes) {
    await target.evaluate(shown => globalThis.showTable(shown), mode)
    await expect(target.locator('[data-entity-id="engine"]')).toBeVisible()
    if (mode.diff || mode.emphasis > 0) await expect(target.locator('.pk-change-pill').first()).toBeVisible()
    await target.evaluate(() => document.fonts.ready)
    // The probe answers its parent: a top-level page is its own.
    const probe = (call: string) =>
      target.evaluate(
        name =>
          new Promise<unknown>((resolve, reject) => {
            const channel = new MessageChannel()
            channel.port1.addEventListener('message', ({data}: MessageEvent<{id: number; result?: unknown; error?: string}>) => {
              if (data.id !== 1) return
              if (data.error) reject(new Error(data.error))
              else resolve(data.result)
            })
            channel.port1.start()
            window.postMessage({projectionsProbe: 0, type: 'connect'}, '*', [channel.port2])
            channel.port1.postMessage({id: 1, call: name})
          }),
        call,
      )
    expect(await probe('labels'), JSON.stringify(mode)).toEqual([])
    expect(await probe('frames'), JSON.stringify(mode)).toEqual([])
  }
})

test('a long changed value wraps within its column, in the diff and while it changes', async ({page: target}) => {
  await target.setContent(await tablePage())
  for (const mode of [
    {diff: true, progress: 1, emphasis: 1, long: true},
    {diff: false, progress: 0.25, emphasis: 0.5, long: true},
  ] satisfies TableMode[]) {
    await target.evaluate(shown => globalThis.showTable(shown), mode)
    const cell = target.locator('[data-entity-id="linter"] > .pk-table-cell').nth(3)
    await expect(cell).toBeVisible()
    const measured = await cell.evaluate(element => {
      const box = element.getBoundingClientRect()
      const rem = Number.parseFloat(getComputedStyle(document.documentElement).fontSize)
      const parts = [...element.querySelectorAll('.pk-change-pill, .pk-table-reserve')].map(part => part.getBoundingClientRect())
      return {width: box.width, limit: 24 * rem, outside: parts.filter(part => part.right > box.right + 0.5).length}
    })
    // Its column grows to 24rem, the cell's padding beside it, and no further: its values wrap inside it.
    expect(measured.width, JSON.stringify(mode)).toBeLessThan(measured.limit + 40)
    expect(measured.outside, JSON.stringify(mode)).toBe(0)
  }
})
