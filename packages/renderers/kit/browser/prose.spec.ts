import {expect, test} from '@playwright/test'
import {build} from 'vite'
import {fileURLToPath} from 'node:url'
import {defaultThemeTokens} from '@githubnext/projections-renderer-sdk/protocol'

/**
 * A changed passage as a word diff (`ProseDiff`) and a clause's lines of prose (`ValueList layout="lines"`, from
 * `listDiff`), in a modified card: in the diff and in each held pane, at desktop and phone width, they pass the renderer
 * checks' measures by construction (no word broken across lines, nothing clipped, no change hue inside another), each
 * pane draws its own revision's words only, and each line takes the list's whole width.
 */
const kit = fileURLToPath(new URL('../', import.meta.url))

let page: Promise<string> | undefined
/** The prose page: the kit's styles and the default light theme's tokens, and `prose-page.ts` bundled. */
function prosePage() {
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
        lib: {entry: 'browser/prose-page.ts', formats: ['iife'], name: 'prosePage', fileName: () => 'prose.js'},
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

for (const pane of ['diff', 'before', 'after'] as const) {
  for (const width of [720, 390]) {
    test(`${pane}: a word diff and lines of prose pass the renderer checks' measures (${width}px)`, async ({page: target}) => {
      await target.setContent(await prosePage())
      await target.evaluate(([shown, size]) => globalThis.showProseDiff(shown, size), [pane, width] as const)
      await target.evaluate(() => document.fonts.ready)
      const {breaks, clipping, accents} = await target.evaluate(() => globalThis.proseChecks())
      expect(breaks).toEqual([])
      expect(clipping).toEqual([])
      expect(accents).toEqual([])
    })
  }
}

test('in the diff, replaced words are struck and the new ones follow, spaced, with code whole on each side', async ({page: target}) => {
  await target.setContent(await prosePage())
  await target.evaluate(() => globalThis.showProseDiff('diff', 720))
  const passage = target.locator('.pk-fact .pk-prose-diff')
  await expect(passage.locator('del.pk-value-mark').first()).toHaveText(/that reviewers read/u)
  await expect(passage.locator('ins.pk-value-mark').first()).toHaveText(/and a correction of a claim its fix made untrue/u)
  // The replacement is spaced from what it replaces, and the flag's dropped part is code on its side.
  expect((await passage.innerText()).replaceAll(/\s+/gu, ' ')).toMatch(
    /summary (Removed: ?)?that reviewers read (Added: ?)?and a correction/u,
  )
  await expect(passage.locator('del code')).toHaveText(['-file'])
})

test('a held pane draws only its own wording, its changes in their hue and nothing struck through', async ({page: target}) => {
  await target.setContent(await prosePage())
  for (const pane of ['before', 'after'] as const) {
    await target.evaluate(shown => globalThis.showProseDiff(shown, 720), pane)
    const card = target.locator('.pk-entity-card')
    await expect(card.locator('del, ins')).toHaveCount(0)
    const text = (await card.innerText()).replaceAll(/\s+/gu, ' ')
    const [own, other] = pane === 'before' ? ['workspace facts show', 'host context shows'] : ['host context shows', 'workspace facts show']
    expect(text, pane).toContain(own)
    expect(text, pane).not.toContain(other)
    // A line only the other revision has is left out.
    const [has, lacks] =
      pane === 'before' ? ['Opening a pull request', 'Replying to a review thread'] : ['Replying to a review thread', 'workspace facts']
    expect(text, pane).toContain(has)
    expect(text, pane).not.toContain(lacks)
    await expect(card.locator('.pk-value-sign')).toHaveCount(0)
  }
})

test('each line of prose wraps across the whole list, a reworded one after its sign', async ({page: target}) => {
  await target.setContent(await prosePage())
  await target.evaluate(() => globalThis.showProseDiff('diff', 720))
  const widths = await target.locator('.pk-value-list[data-layout="lines"]').evaluate(list => {
    const full = list.getBoundingClientRect().width
    return [...list.querySelectorAll(':scope > .pk-value-item')].map(item => {
      const range = document.createRange()
      range.selectNodeContents(item)
      const lines = new Set([...range.getClientRects()].filter(rect => rect.width > 0).map(rect => Math.round(rect.top))).size
      return {lines, share: Math.max(...[...range.getClientRects()].map(rect => rect.right)) - list.getBoundingClientRect().left, full}
    })
  })
  // A line that wraps reaches at least most of the list's width before it does.
  for (const {lines, share, full} of widths) if (lines > 1) expect(share / full).toBeGreaterThan(0.85)
  await expect(target.locator('.pk-value-item .pk-value-sign[data-change-hue="modified"]')).toHaveCount(2)
})

test('unpainted items in a card marked around them leave the card its fill, and still state their change', async ({page: target}) => {
  await target.setContent(await prosePage())
  const fill = () => target.locator('.pk-entity-card').evaluate(card => getComputedStyle(card).getPropertyValue('--pk-region-fill').trim())
  await target.evaluate(() => globalThis.showUnpainted(true))
  // Painted, the items hold changes: the card is drawn neutral, its fill drained (nesting.css).
  const drained = await fill()
  await target.evaluate(() => globalThis.showUnpainted(false))
  const own = await fill()
  expect(own).not.toEqual(drained)
  expect(own).not.toEqual('transparent')
  const {accents} = await target.evaluate(() => globalThis.proseChecks())
  expect(accents).toEqual([])
  // Each item still says its change in words, and keeps its sign.
  await expect(target.locator('.pk-value-item .sr-only')).toHaveText(['Added:', 'Added:', 'Added:'].map(word => new RegExp(word, 'u')))
  await expect(target.locator('.pk-value-item .pk-value-sign')).toHaveCount(3)
})
