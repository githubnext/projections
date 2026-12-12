import {expect, test, type Page} from '@playwright/test'
import {build} from 'vite'
import {fileURLToPath} from 'node:url'
import {defaultThemeTokens} from '@githubnext/projections-renderer-sdk/protocol'

/**
 * A `ValueList` whose changed items' signs grow on the progress clock (`ValueItem.sign`, as a `Chip`'s numeric `sign`)
 * draws a changed item at 0 exactly as an unchanged one, and, as its sign grows in, moves nothing around it: every
 * item and line of the list keeps its place whatever the growth and the host's highlighting, measured by the
 * stable-layout check's growth probe.
 */
const kit = fileURLToPath(new URL('../', import.meta.url))
const probeScript = fileURLToPath(new URL('../../testing/dist/probe.js', import.meta.url))

let page: Promise<string> | undefined
/** The step sign page: the kit's styles and the default light theme's tokens, and `step-sign-page.ts` bundled. */
function stepSignPage() {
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
        lib: {entry: 'browser/step-sign-page.ts', formats: ['iife'], name: 'stepSignPage', fileName: () => 'step-signs.js'},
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

/** What the checks' probe answers to `call` on a top-level page, its own parent. */
const probe = (target: Page, call: string) =>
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

/** Every item's box, and the list's, at a growth and highlighting. */
const boxes = async (target: Page, growth: number, highlighting: number, selectable: boolean) => {
  await target.evaluate(([shown, lit, select]) => globalThis.showSigns(shown, lit, select), [growth, highlighting, selectable] as const)
  await target.evaluate(() => document.fonts.ready)
  return target
    .locator('.pk-value-list, .pk-value-item')
    .evaluateAll(each => each.map(element => JSON.stringify(element.getBoundingClientRect())))
}

for (const selectable of [false, true]) {
  test(`a growing sign moves nothing, whatever the growth and highlighting${selectable ? ', items selectable' : ''}`, async ({
    page: target,
  }) => {
    await target.setContent(await stepSignPage())
    await target.addScriptTag({path: probeScript})
    const at = await boxes(target, 0, 1, selectable)
    // At 0 too, grown whole by the probe, each item keeps its box: its sign's room is kept by an empty sign box.
    expect(await probe(target, 'growth'), 'growth 0').toEqual([])
    for (const growth of [0.25, 0.5, 1]) {
      for (const highlighting of [1, 0]) {
        expect(await boxes(target, growth, highlighting, selectable), `growth ${growth}, highlighting ${highlighting}`).toEqual(at)
        expect(await probe(target, 'growth'), `growth ${growth}`).toEqual([])
      }
    }
    // Drawn with its sign whole, the list is marked.
    await expect(target.locator('.pk-value-sign')).toHaveCount(4)
    // Stepping, the modified item shows only its value, never its previous one before it.
    await expect(target.locator('.pk-value-list')).not.toContainText('issueKind')
  })
}

for (const selectable of [false, true]) {
  test(`at growth 0 the list is drawn as an unchanged one${selectable ? ', items selectable' : ''}`, async ({page: target}) => {
    await target.setContent(await stepSignPage())
    // The list as drawn, without the growing marks' own attributes and empty sign boxes (the room they keep is no paint).
    const drawn = async (plain: boolean) => {
      await target.evaluate(([select, unchanged]) => globalThis.showSigns(0, 1, select, unchanged), [selectable, plain] as const)
      return target
        .locator('.pk-value-list')
        .evaluate(list =>
          list.outerHTML
            .replaceAll(/ data-projections-grows="" style="[^"]*"/gu, '')
            .replaceAll('<span class="pk-value-sign" aria-hidden="true"></span>', ''),
        )
    }
    const plain = await drawn(true)
    expect(plain).toContain('closedByPullRequestsReferences')
    expect(plain).not.toContain('issueKind')
    expect(await drawn(false)).toEqual(plain)
  })
}
