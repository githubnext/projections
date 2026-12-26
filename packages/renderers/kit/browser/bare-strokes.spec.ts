import {readFileSync} from 'node:fs'
import {fileURLToPath} from 'node:url'
import {expect, test, type Page} from '@playwright/test'
import {build, type Rollup} from 'vite'
import {defaultThemeTokens} from '@githubnext/projections-renderer-sdk/protocol'
import type {BadgeCell} from './badge-page.js'

/**
 * A bare `+` or `−`, an inline status mark before what it marks, is as crisp as a hinted text sign: each of its straight
 * bars covers whole pixel rows or columns, one device pixel per CSS pixel thick, with no half-inked row or column beside
 * it, and the `+`'s arms are even about its center. So it is drawn by the kit's `Icon` (a CSS mask, icons.css's bare
 * variant), its `SvgIcon` (an SVG mask, each in an SVG of its own and every size together in one) and the SDK's `ChangeMark` (a summary bar's mark, `iconMaskStyle`), at the
 * sizes inline marks are set at, wherever a fractional layout puts them, at 1x and 2x.
 */
const kit = fileURLToPath(new URL('../', import.meta.url))
const tokens = defaultThemeTokens('light')
const densities = [1, 2]
/** At most this much of a pixel inked is clear of the mark; at least `1 - partial`, inked whole. */
const partial = 0.02
/** How much more one arm of a `+` may ink than the other, in device pixels: its round ends antialiased. */
const evenArms = 0.25
/** A row or column inked at least this many CSS px of its length is a bar, not a cross-section of the other bar. */
const barRun = 3

function rollupOutputs(built: Awaited<ReturnType<typeof build>>): readonly Rollup.RollupOutput[] {
  if (Array.isArray(built)) return built
  if ('output' in built) return [built]
  return []
}

let page: Promise<string> | undefined
/** The badge page (badge-page.ts): the SDK's icons.css and icon tokens, black marks on white. */
function strokePage() {
  page ??= (async () => {
    const built = await build({
      root: kit,
      configFile: false,
      logLevel: 'warn',
      define: {'process.env.NODE_ENV': '"production"'},
      build: {
        write: false,
        minify: true,
        lib: {entry: 'browser/badge-page.ts', formats: ['iife'], name: 'badgePage', fileName: () => 'badges.js'},
      },
    })
    const script = rollupOutputs(built)
      .flatMap(result => result.output.flatMap(chunk => (chunk.type === 'chunk' ? [chunk.code] : [])))
      .join('\n')
    // A `ChangeMark` is a host's own UI, where icons.css doesn't reach: its own `data-icon` draws nothing there.
    const css = readFileSync(new URL('../../sdk/icons.css', import.meta.url), 'utf8')
    const variables = Object.entries(tokens)
      .filter(([name]) => name.startsWith('icon-'))
      .map(([name, value]) => `--projections-${name}: ${value};`)
      .join('\n')
    // As a renderer's document is (the SDK's Vite plugin): without it a phone lays the page out 980 px wide and zooms it
    // out, so no CSS pixel is a whole device pixel.
    return `<!doctype html><html><head><meta name="viewport" content="width=device-width, initial-scale=1"><style>:root{${variables}} ${css} html,body{margin:0;background:#fff;color:#000;font-family:sans-serif} [data-change-mark]{-webkit-mask:none;mask:none}</style></head><body><div id="root"></div><script>${script.replaceAll('</script', '<\\/script')}</script></body></html>`
  })()
  return page
}

/** A cell's `data-cell` on the badge page. */
const key = (cell: BadgeCell) => `${cell.kind}-${cell.name}-${cell.size}-${cell.variant ?? ''}-${cell.x}-${cell.y}`

/** Every mark, at each size an inline mark is set at, each a fraction of a pixel further along and down. */
const cells: BadgeCell[] = (['icon', 'svg-icon', 'svg-icons', 'change-mark'] as const).flatMap((kind, row) =>
  (['added', 'removed'] as const).flatMap((name, pair) =>
    (kind === 'change-mark' ? [12] : [12, 13, 14, 16]).flatMap((size, column) =>
      [0, 0.25, 0.5, 0.75].map((fraction, step) => ({
        name,
        kind,
        size,
        variant: 'bare' as const,
        x: 8 + (column * 4 + step) * 28 + fraction,
        y: 8 + (row * 2 + pair) * 32 + fraction,
      })),
    ),
  ),
)

interface Strokes {
  cell: string
  /**
   * The mean ink of each row across the horizontal bar, between its ends and clear of the vertical bar, that has any:
   * the bar's rows, and any half-inked row beside them. Then the same of each column down the vertical bar (`+` only).
   */
  across: number[]
  down: number[]
  /** Each arm's ink past the other bar, in device pixels inked: left and right, then up and down (`+` only). */
  arms: number[]
}

async function strokes(target: Page, density: number): Promise<Strokes[]> {
  await target.evaluate(shown => globalThis.showBadges(shown), cells)
  await expect(target.locator('[data-cell]')).toHaveCount(cells.length)
  const boxes = await target.evaluate(
    keys =>
      keys.map(cell => {
        const element = document.querySelector(`[data-cell="${cell}"]`)
        // A `ChangeMark` draws in its own box, inside the one it marks with `data-icon`.
        const drawn = element?.matches('svg, g')
          ? element
          : (element?.querySelector('[data-change-mark] > span') ?? element?.querySelector('[data-icon]'))
        const {x, y, width, height} = (drawn ?? document.body).getBoundingClientRect()
        return {cell, x, y, width, height}
      }),
    cells.map(key),
  )
  await target.evaluate(
    () =>
      new Promise(resolve => {
        requestAnimationFrame(() => {
          requestAnimationFrame(resolve)
        })
      }),
  )
  const shot = await target.screenshot({scale: 'device', fullPage: true})
  return target.evaluate(
    async ([url, shown, scale, clear, run]) => {
      const image = new Image()
      image.src = url
      await image.decode()
      const canvas = document.createElement('canvas')
      canvas.width = image.naturalWidth
      canvas.height = image.naturalHeight
      const context = canvas.getContext('2d', {willReadFrequently: true})
      if (!context) throw new Error('No 2D canvas context')
      context.drawImage(image, 0, 0)
      const data = context.getImageData(0, 0, canvas.width, canvas.height).data
      // Black on white: how much of a pixel is inked.
      const ink = (x: number, y: number) => 1 - (data[(y * canvas.width + x) * 4] ?? 255) / 255
      return shown.map(({cell, x, y, width, height}) => {
        const left = Math.floor(x * scale),
          top = Math.floor(y * scale),
          right = Math.ceil((x + width) * scale),
          bottom = Math.ceil((y + height) * scale)
        const range = (from: number, to: number) => Array.from({length: to - from}, (_, index) => from + index)
        const columns = range(left, right),
          rows = range(top, bottom)
        const sum = (values: number[]) => values.reduce((total, value) => total + value, 0)
        // The glyph's ink box, and its bars: a row or column inked at least `run` CSS px of its length.
        const inkedColumns = columns.filter(column => rows.some(row => ink(column, row) > 0.5))
        const inkedRows = rows.filter(row => columns.some(column => ink(column, row) > 0.5))
        const barRows = rows.filter(row => sum(columns.map(column => ink(column, row))) >= run * scale)
        const barColumns = columns.filter(column => sum(rows.map(row => ink(column, row))) >= run * scale)
        const [first = 0, last = 0] = [inkedColumns[0], inkedColumns.at(-1)]
        const [highest = 0, lowest = 0] = [inkedRows[0], inkedRows.at(-1)]
        // Inside each bar's ends (its round caps antialiased, as a text sign's ends are), clear of the other bar.
        const along = range(first + 1, last).filter(column => !barColumns.includes(column))
        const through = range(highest + 1, lowest).filter(row => !barRows.includes(row))
        const mean = (values: number[]) => (values.length ? sum(values) / values.length : 0)
        const across = rows.map(row => mean(along.map(column => ink(column, row)))).filter(value => value > clear)
        const down = barColumns.length
          ? columns.map(column => mean(through.map(row => ink(column, row)))).filter(value => value > clear)
          : []
        // Each arm's ink along its bar's middle row or column, so an antialiased round end counts as much as it inks.
        const [row = 0, column = 0] = [barRows[0], barColumns[0]]
        const arms = barColumns.length
          ? [
              sum(range(left, barColumns[0] ?? 0).map(at => ink(at, row))),
              sum(range((barColumns.at(-1) ?? 0) + 1, right).map(at => ink(at, row))),
              sum(range(top, barRows[0] ?? 0).map(at => ink(column, at))),
              sum(range((barRows.at(-1) ?? 0) + 1, bottom).map(at => ink(column, at))),
            ]
          : []
        return {cell, across, down, arms}
      })
    },
    [`data:image/png;base64,${shot.toString('base64')}`, boxes, density, partial, barRun] as const,
  )
}

for (const density of densities) {
  test.describe(`at ${density}x`, () => {
    test.use({deviceScaleFactor: density, viewport: {width: 600, height: 300}})
    test(`a bare + and − cover whole pixel rows and columns, as crisp as a hinted text sign (${density}x)`, async ({page: target}) => {
      await target.setContent(await strokePage())
      // Each CSS pixel is `density` whole device pixels, or no stroke could cover whole rows.
      expect(await target.evaluate(() => [devicePixelRatio, visualViewport?.scale ?? 1])).toEqual([density, 1])
      const measured = await strokes(target, density)
      expect(measured).toHaveLength(cells.length)
      for (const {cell, across, down, arms} of measured) {
        const plus = cell.includes('-added-')
        const whole = (values: number[]) => values.map(value => (value >= 1 - partial ? 1 : value))
        expect
          .soft(whole(across), `${cell}: its horizontal bar's rows, inked whole, none half beside them`)
          .toEqual(Array.from({length: density}, () => 1))
        expect
          .soft(whole(down), `${cell}: its vertical bar's columns, inked whole, none half beside them`)
          .toEqual(plus ? Array.from({length: density}, () => 1) : [])
        if (plus) {
          const [leftArm = 0, rightArm = 0, upArm = 0, downArm = 0] = arms
          expect.soft(Math.abs(leftArm - rightArm), `${cell}: arms even across (${leftArm}, ${rightArm})`).toBeLessThanOrEqual(evenArms)
          expect.soft(Math.abs(upArm - downArm), `${cell}: arms even down (${upArm}, ${downArm})`).toBeLessThanOrEqual(evenArms)
        }
      }
    })
  })
}
