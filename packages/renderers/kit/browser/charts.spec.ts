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

test('the text-breaks probe finds a list separator alone on a line, and a long word that fits is never cut', async ({page: target}) => {
  await target.setContent(await chartPage())
  await target.evaluate(() => globalThis.showChart(720))
  // Whatever its value ends in and whatever the separator, one forced onto a line of its own (a block item, with a
  // line break before it) is found.
  await target.locator('.pk').evaluate(root => {
    const fixture = document.createElement('div')
    fixture.innerHTML = `
      <ul class="pk-value-list" data-separator="dot"><li class="pk-value-item" style="display:block"><span>References</span><br><span class="pk-value-separator"> ·</span></li><li class="pk-value-item">x</li></ul>
      <ul class="pk-value-list" data-separator="comma"><li class="pk-value-item" style="display:block"><span>fn(args)</span><br><span class="pk-value-separator">,</span></li><li class="pk-value-item">y</li></ul>
      <ul class="pk-value-list hidden-end" data-separator="comma"><li class="pk-value-item"><span>value<span hidden>details</span></span><span class="pk-value-separator">,</span></li><li class="pk-value-item">w</li></ul>
      <ul class="pk-value-list fits" data-separator="comma"><li class="pk-value-item"><span class="pk-value-body"><span class="pk-value-text"><span class="pk-breakable"><span class="pk-unbreakable"><span class="pk-unbreakable-text">abcdefghijkl</span></span></span></span><span class="pk-value-separator" aria-hidden="true">,</span></span></li><li class="pk-value-item">z</li></ul>`
    root.prepend(fixture)
  })
  const found = (await target.evaluate(() => globalThis.textBreaks())).map(item => item.text)
  expect(found).toEqual(expect.arrayContaining([expect.stringContaining('References| ·'), expect.stringContaining('fn(args)|,')]))
  // A separator beside a value whose last text is hidden is where it should be.
  expect(found.filter(text => text.includes('details') || text.includes('value|'))).toEqual([])
  // A word of twelve letters or more, set whole, isn't cut where its item has room for it and its separator.
  const cut = await target
    .locator('.fits .pk-unbreakable-text')
    .evaluateAll(texts => texts.filter(text => text.scrollWidth > text.clientWidth + 0.5).map(text => text.textContent))
  expect(cut).toEqual([])
})

test('a long word set whole keeps its start in a line with a hanging indent', async ({page: target}) => {
  await target.setContent(await chartPage())
  await target.evaluate(() => globalThis.showChart(720))
  // A signature whose further lines are indented (a negative text-indent, padded back): the word's own box doesn't take
  // the indent, which would draw its first letters outside the box it clips to.
  await target.locator('.pk').evaluate(root => {
    const fixture = document.createElement('div')
    fixture.className = 'hanging'
    fixture.style.cssText = 'padding-left: 32px; text-indent: -16px; white-space: pre-wrap'
    fixture.innerHTML = `<span class="pk-breakable">System.<span class="pk-wbr"></span><span class="pk-unbreakable"><span class="pk-unbreakable-text">Collections.</span></span><span class="pk-wbr"></span>Generic</span>`
    root.prepend(fixture)
  })
  const cut = await target
    .locator('.hanging .pk-unbreakable-text')
    .evaluateAll(texts => texts.filter(text => text.scrollWidth > text.clientWidth + 0.5).map(text => text.textContent))
  expect(cut).toEqual([])
})

for (const width of [720, 390, 300]) {
  test(`a group's long meta is never clipped (${width}px)`, async ({page: target}) => {
    await target.setContent(await chartPage())
    await target.evaluate(shown => globalThis.showChart(shown), width)
    await expect(target.locator('.pk-group-meta').first()).toBeVisible()
    expect(await target.evaluate(() => globalThis.clipping())).toEqual([])
  })
}
