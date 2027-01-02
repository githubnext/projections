import {expect, test} from '@playwright/test'
import {build} from 'vite'
import {fileURLToPath} from 'node:url'
import {defaultThemeTokens} from '@githubnext/projections-renderer-sdk/protocol'

/**
 * Every kit part that marks a changed value (a changed chip, a `ValueList` chip's old and new values in words, a prose
 * diff's inline code, a passage's rewrite, an added card, a row that arrives on its own) breaks a run of code too long for its line where the line ends
 * rather than cutting it, so no change in it is hidden, and the `wrap-before-cut` measure finds nothing to report there
 * (forem trial F-4aa6cb580260).
 */
const kit = fileURLToPath(new URL('../', import.meta.url))
const kinds = ['chip', 'value-list', 'prose-diff', 'passage-rewrite', 'added-card', 'added-fact'] as const

let page: Promise<string> | undefined
/** The changed-run page: the kit's styles and the default light theme's tokens, and `changed-run-page.ts` bundled. */
function changedRunPage() {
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
        lib: {entry: 'browser/changed-run-page.ts', formats: ['iife'], name: 'changedRunPage', fileName: () => 'changed-runs.js'},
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

for (const kind of kinds) {
  test(`a run of code in a changed value breaks where its line ends, never cut: ${kind}`, async ({page: target}) => {
    await target.setContent(await changedRunPage())
    for (const width of [100, 140]) {
      await target.evaluate(([given, shown]) => globalThis.showChangedRun(given, shown), [kind, width] as const)
      expect(await target.evaluate(() => globalThis.cutWords()), `${width}px`).toEqual([])
      expect(
        (await target.evaluate(() => globalThis.cuts())).map(found => found.text),
        `${width}px`,
      ).toEqual([])
      expect(await target.evaluate(() => globalThis.breaks()), `${width}px`).toEqual([])
      // No place in the run is a better break than another: each of its lines but the last fills to its end.
      expect(await target.evaluate(() => globalThis.earlyLineEnds()), `${width}px`).toEqual([])
    }
  })
}

test("a run's `|` is no better a place to break than any other: each line but the last fills to its end", async ({page: target}) => {
  await target.setContent(await changedRunPage())
  const runs = [
    String.raw`(?:www|internationalization)\.`,
    String.raw`(?:w{3}internationalization|m)\.`,
    String.raw`(?:www)?internationalization$`,
    String.raw`^\d+internationalization\b`,
  ]
  for (const run of runs) {
    for (const width of [100, 140, 180, 220]) {
      await target.evaluate(([shown, label]) => globalThis.showAlternation(shown, label), [width, run] as const)
      expect(await target.evaluate(() => globalThis.earlyLineEnds()), `${run} at ${width}px`).toEqual([])
      expect(await target.evaluate(() => globalThis.breaks()), `${run} at ${width}px`).toEqual([])
    }
  }
})
