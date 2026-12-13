import {expect, test} from '@playwright/test'
import {build} from 'vite'
import {fileURLToPath} from 'node:url'
import {defaultThemeTokens} from '@githubnext/projections-renderer-sdk/protocol'

/**
 * A change's arrow (`ChangeArrow`) and a replacement laid out with it (`Replacement`, a `ValueChange` with both values on
 * a line, pills or text): `old → new` where the pair fits its line, else the new value on a line of its own under the
 * old, after the arrow turned down (↳). Measured on the page: the shaft on the centre of the value it points at, the
 * stem where the old pill's bottom edge turns straight and rising to the top of the new value, the room after the
 * arrowhead and above the stem the same, all on whole pixels.
 */
const kit = fileURLToPath(new URL('../', import.meta.url))

let page: Promise<string> | undefined
/** The replacement page: the kit's styles and the default light theme's tokens, and `replacement-page.ts` bundled. */
function replacementPage() {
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
        lib: {entry: 'browser/replacement-page.ts', formats: ['iife'], name: 'replacementPage', fileName: () => 'replacements.js'},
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

/** How far a measured line may fall from where it belongs: half a pixel, the rounding to a whole one. */
const half = 0.5
/** Sub-pixel slack between edges the browser rounds apart. */
const slack = 0.01

test('a replacement reads old → new where it fits and ↳ new under the old where it wraps, its arrow on whole pixels', async ({
  page: target,
}) => {
  await target.setViewportSize({width: 1280, height: 900})
  await target.setContent(await replacementPage())
  for (const width of [1280, 390]) {
    await target.evaluate(shown => globalThis.showReplacements(shown), width)
    const replacements = await target.evaluate(() => globalThis.replacementBoxes())
    // The card's version bump fits its line at either width, as pills and as text; its long rename doesn't.
    expect(
      replacements.slice(0, 4).map(replacement => [replacement.kind, replacement.wrapped]),
      `${width}px`,
    ).toEqual([
      ['pills', false],
      ['pills', true],
      ['text', false],
      ['text', true],
    ])
    for (const replacement of replacements) {
      const at = `${width}px, ${replacement.id} (${replacement.kind})`
      const {was, now, glyph, stem} = replacement
      // The shaft on the centre of the value it points at.
      expect(Math.abs(replacement.shaft - (now.top + now.bottom) / 2), `${at}: the shaft is centred`).toBeLessThanOrEqual(half + slack)
      const tip = now.left - glyph.right
      expect(Math.abs(tip - Math.round(tip)), `${at}: whole pixels after the arrowhead`).toBeLessThan(slack)
      if (!replacement.wrapped) {
        expect(replacement.arrow, at).toBe('across')
        expect(Math.abs(now.top - was.top), `${at}: on one line`).toBeLessThan(1)
        // As much room before the arrow as after it.
        expect(Math.abs(glyph.left - was.right - tip), `${at}: the arrow's gaps`).toBeLessThan(slack)
        continue
      }
      expect(replacement.arrow, at).toBe('down')
      expect(stem, at).not.toBeNull()
      if (!stem) continue
      expect(now.top, `${at}: the new value under the old`).toBeGreaterThanOrEqual(was.bottom - slack)
      // The stem where the old pill's bottom edge turns straight (its start, for text), rising to the new value's top.
      expect(Math.abs(stem.left - replacement.radiusEnd), `${at}: the stem at the radius' end`).toBeLessThanOrEqual(half + slack)
      expect(Math.abs(stem.top - now.top), `${at}: the stem from the new value's top`).toBeLessThan(slack)
      // The room above the stem is the room after the arrowhead.
      expect(Math.abs(stem.top - was.bottom - tip), `${at}: the gaps above the stem and after the arrowhead`).toBeLessThanOrEqual(
        half + slack,
      )
      const indent = now.left - was.left
      expect(Math.abs(indent - Math.round(indent)), `${at}: the new value set in by whole pixels`).toBeLessThan(slack)
    }
  }
})

test('a replacement turns its arrow back across when its line widens to hold both values', async ({page: target}) => {
  await target.setViewportSize({width: 1280, height: 900})
  await target.setContent(await replacementPage())
  await target.evaluate(() => globalThis.showReplacements(390))
  const table = async () => (await target.evaluate(() => globalThis.replacementBoxes())).slice(4).map(replacement => replacement.arrow)
  expect(await table()).toEqual(['down', 'down'])
  // The frame widened: measured again as the table's cells widen, its changes fit their lines.
  await target.evaluate(() => {
    const frame = document.querySelector<HTMLElement>('.pk')
    if (frame) frame.style.width = '2400px'
  })
  await expect.poll(table).toEqual(['across', 'across'])
})

test('a ChangeArrow held with its pill centres on that pill beside a taller one, and pointing down rises to its top', async ({
  page: target,
}) => {
  await target.setContent(await replacementPage())
  await target.evaluate(() => globalThis.showArrows())
  const [across, down] = await target.evaluate(() => globalThis.arrowBoxes())
  expect(across?.layout).toBe('across')
  expect(across?.stem).toBeNull()
  expect(Math.abs((across?.shaft ?? 0) - (across?.pillCentre ?? 0))).toBeLessThanOrEqual(half + slack)
  expect(down?.layout).toBe('down')
  expect(Math.abs((down?.shaft ?? 0) - (down?.pillCentre ?? 0))).toBeLessThanOrEqual(half + slack)
  // Its stem from the pill's top, turning into the shaft through a rounded corner: half the pill's radius.
  expect(Math.abs((down?.stem?.top ?? -1) - (down?.pillTop ?? 0))).toBeLessThan(slack)
  expect(down?.corner).toBeGreaterThan(0)
})

test('a Replacement on its own lays out bare text and bare pills, and a word longer than its line stays in it', async ({page: target}) => {
  await target.setContent(await replacementPage())
  await target.evaluate(() => globalThis.showStandalone())
  const boxes = await target.evaluate(() => globalThis.standaloneBoxes())
  // Old and new as text nodes, too long for the box beside each other: measured from the old text itself, it wraps (↳).
  expect(boxes.textWrapped).toBe(true)
  expect(boxes.textArrow).toBe(true)
  // Two pills with no classes on the replacement: the row's gap before the arrow.
  expect(Math.abs(boxes.pillGap - 4)).toBeLessThan(slack)
  // A word longer than its line is cut in its mark, never past the box.
  expect(boxes.overflow).toBeLessThanOrEqual(slack)
  // Bare text sides in an identifier that wraps between them are read apart: no break inside a word.
  expect(boxes.breaks).toEqual([])
})
