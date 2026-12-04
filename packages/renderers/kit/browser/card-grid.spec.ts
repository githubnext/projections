import {expect, test} from '@playwright/test'
import {build} from 'vite'
import {fileURLToPath} from 'node:url'
import {defaultThemeTokens} from '@githubnext/projections-renderer-sdk/protocol'
import type {GridMode} from './card-grid-page.js'

/**
 * A `CardGrid` folds a dozen or more of its cards removed together into one card in their removed style, which presents
 * them to the host and opens them in place.
 */
const kit = fileURLToPath(new URL('../', import.meta.url))

let page: Promise<string> | undefined
/** The card grid page: the kit's styles and the default light theme's tokens, and `card-grid-page.ts` bundled. */
function gridPage() {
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
        lib: {entry: 'browser/card-grid-page.ts', formats: ['iife'], name: 'cardGridPage', fileName: () => 'grid.js'},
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

const legacy = Array.from({length: 14}, (_, index) => `legacy-${String(index + 1).padStart(2, '0')}`)

for (const mode of [
  {diff: true, emphasis: 1},
  {diff: false, emphasis: 1},
] satisfies GridMode[]) {
  test(`a card grid folds 14 removed jobs into one card that opens in place (${mode.diff ? 'diff' : 'transition'})`, async ({
    page: target,
  }) => {
    await target.setContent(await gridPage())
    await target.evaluate(shown => globalThis.showGrid(shown), mode)
    const fold = target.locator('.pk-mass-fold')
    await expect(fold).toHaveCount(1)
    await expect(fold).toHaveText(/14 jobs removed/u)
    await expect(fold).toHaveAttribute('data-fold', 'closed')
    // Closed, the fold presents every job it folds, so the host's selection of one finds it, and they take no room.
    expect(JSON.parse((await fold.getAttribute('data-entity-aliases')) ?? '[]')).toEqual(legacy)
    await expect(target.locator('[data-entity-id^="legacy-"]')).toHaveCount(0)
    await expect(target.locator('[data-entity-id="build"]')).toBeVisible()
    // It is drawn in the removed style its jobs share.
    if (mode.diff) await expect(fold).toHaveAttribute('data-change', 'removed')
    else await expect(fold).toHaveAttribute('data-status', 'removed')
    // Opening it draws the jobs after it, and selects nothing; the fold stays, as the way to fold them again.
    await fold.getByRole('button').click()
    await expect(target.locator('[data-entity-id^="legacy-"]')).toHaveCount(14)
    await expect(fold).toHaveText(/Hide 14 removed jobs/u)
    await expect(fold.getByRole('button')).toHaveAttribute('aria-expanded', 'true')
    expect(await fold.getAttribute('data-entity-aliases')).toBeNull()
    expect(await target.evaluate(() => globalThis.selected)).toEqual([])
    await fold.getByRole('button').click()
    await expect(target.locator('[data-entity-id^="legacy-"]')).toHaveCount(0)
  })
}
