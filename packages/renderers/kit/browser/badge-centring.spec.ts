import {readFileSync} from 'node:fs'
import {fileURLToPath} from 'node:url'
import {expect, test, type Page} from '@playwright/test'
import {build, type Rollup} from 'vite'
import {defaultThemeTokens, type IconName, type IconVariant} from '@githubnext/projections-renderer-sdk/protocol'
import type {BadgeCell} from './badge-page.js'

/**
 * Every glyph drawn inside a frame, centred in it in pixels: the bounding box of the glyph's ink (a filled icon's cut
 * out of its disc, an outline icon's inside its ring) is centred on the frame's own ink box, as rasterised by the kit's
 * `Icon` (a CSS mask) and `SvgIcon` (an SVG mask), within a quarter of a CSS pixel on each axis, at 16px, at 1x, 2x and
 * 3x, dark on light and light on dark. A glyph drawn off its box's centre on purpose (`check`, optically) is held to
 * its drawn offset instead. The marks and the drawn icons beside them in a table are measured in each framed variant,
 * and `error` and `info`, outline icons whose ring is part of their own glyph, as they are.
 */
const kit = fileURLToPath(new URL('../', import.meta.url))
const densities = [1, 2, 3]
const size = 16
/** A frame's box, in its glyphs' units. */
const box = 24
/** How far each frame's inside reaches from its centre, in units: inside it is the glyph, and nothing of the frame. */
const insides = {
  // The disc's radius is 11; its glyphs reach no further than 8.
  filled: 9.5,
  // The ring's inner edge: its radius, 9.875, less half its stroke, 2.25.
  outline: 8.75,
  // Lucide's circle, radius 10 at a stroke of 2.25.
  lucide: 8.875,
}
/** How far a glyph's box may be from where it is drawn, in CSS px, on each axis. */
const tolerance = 0.25
/**
 * The same, for an SVG mask (`SvgIcon`) at 1x in Linux's WebKit, which rasterises it a hair past a quarter pixel off
 * (WebKit 27.2, Playwright 1.66): the outline `added` glyph measures -0.19, 0.25 CSS px there, where macOS's WebKit
 * and Chromium measure 0.00, and the same glyph as a CSS mask (`Icon`) is centred there too. A glyph drawn off its
 * centre is still caught.
 */
const linuxWebKitSvgMaskTolerance = 0.3

const framed: readonly IconName[] = ['check', 'search', 'x', 'added', 'removed', 'blocked']
const ringed: readonly IconName[] = ['error', 'info']
const variants = ['filled', 'outline'] as const satisfies readonly IconVariant[]
const grounds = [
  {mode: 'light', ink: '#000000', ground: '#ffffff'},
  {mode: 'dark', ink: '#f0f6fc', ground: '#0d1117'},
] as const

const tokens = defaultThemeTokens('light')
/**
 * Where each glyph's ink box is drawn from its frame's centre, in units, where it isn't on it: the check, set lower
 * optically (icons.ts, `badgeGlyphs`), and drawn smaller about the centre in its outline variant.
 */
const drawnOffsets: Partial<Record<IconName, {x: number; y: number}>> = {check: {x: 0, y: 0.375}}

/** A Vite library build's outputs: one, or one per format; a watcher has none. */
function rollupOutputs(built: Awaited<ReturnType<typeof build>>): readonly Rollup.RollupOutput[] {
  if (Array.isArray(built)) return built
  return 'output' in built ? [built] : []
}

let page: Promise<string> | undefined
/** The badge page: the SDK's icons.css and default tokens, and `badge-page.ts` bundled. */
function badgePage() {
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
    const outputs = rollupOutputs(built)
    const script = outputs.flatMap(result => result.output.flatMap(chunk => (chunk.type === 'chunk' ? [chunk.code] : []))).join('\n')
    const css = readFileSync(new URL('../../sdk/icons.css', import.meta.url), 'utf8')
    const variables = Object.entries(tokens)
      .filter(([name]) => name.startsWith('icon-'))
      .map(([name, value]) => `--projections-${name}: ${value};`)
      .join('\n')
    return `<!doctype html><html><head><style>:root{${variables}} ${css} html,body{margin:0;background:#808080}</style></head><body><div id="root"></div><script>${script.replaceAll('</script', '<\\/script')}</script></body></html>`
  })()
  return page
}

interface Cell extends BadgeCell {
  inside: number
  /** The glyph is cut out of the frame (filled), rather than drawn inside it. */
  cut: boolean
}

interface Measured {
  cell: Cell
  /** The frame's ink box's centre and the glyph's, in CSS px from the icon's box's top left. */
  frame: {x: number; y: number}
  glyph: {x: number; y: number}
}

async function measure(target: Page, cells: Cell[], density: number): Promise<Measured[]> {
  await target.evaluate(
    values =>
      Promise.all(
        values.map(value => {
          const image = new Image()
          image.src = /^url\("(.*)"\)$/u.exec(value)?.[1] ?? ''
          return image.decode()
        }),
      ),
    Object.values(tokens).filter(value => value.startsWith('url(')),
  )
  await target.evaluate(shown => globalThis.showBadges(shown), cells)
  await expect(target.locator('.pk-svg-icon rect')).toHaveCount(cells.filter(cell => cell.kind === 'svg-icon').length)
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
    async ([url, shownCells, unit, scale]) => {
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
      const rgb = (hex: string | undefined) => [1, 3, 5].map(start => Number.parseInt((hex ?? '#000000').slice(start, start + 2), 16))
      const at = (values: ArrayLike<number>, index: number) => values[index] ?? 0
      // Bounds of a profile's inked run, to a fraction of a pixel: an edge pixel's coverage places the edge within it.
      const bounds = (profile: Map<number, number>) => {
        const inked = [...profile].filter(([, value]) => value > 0.05).toSorted(([a], [b]) => a - b)
        const first = inked[0]
        const last = inked.at(-1)
        if (!first || !last) return [Number.NaN, Number.NaN] as const
        return [first[0] + 1 - first[1], last[0] + last[1]] as const
      }
      const middle = (profile: Map<number, number>) => {
        const [start, end] = bounds(profile)
        return (start + end) / 2
      }
      return shownCells.map(cell => {
        const ink = rgb(cell.ink)
        const ground = rgb(cell.ground)
        const span = ink.reduce((sum, value, index) => sum + (value - at(ground, index)) ** 2, 0)
        // How much of a pixel the icon covers: where its color sits between the ground's and the ink's.
        const coverage = (x: number, y: number) => {
          const index = (y * canvas.width + x) * 4
          const dot = ink.reduce(
            (sum, value, channel) => sum + (at(data, index + channel) - at(ground, channel)) * (value - at(ground, channel)),
            0,
          )
          return Math.min(1, Math.max(0, dot / span))
        }
        const left = Math.round(cell.x * scale)
        const top = Math.round(cell.y * scale)
        const side = Math.round(cell.size * scale)
        // The frame: all the icon's ink, its outer edge the disc's or the ring's.
        const columns = new Map<number, number>()
        const rows = new Map<number, number>()
        for (let row = top; row < top + side; row++) {
          for (let column = left; column < left + side; column++) {
            const value = coverage(column, row)
            columns.set(column, Math.max(columns.get(column) ?? 0, value))
            rows.set(row, Math.max(rows.get(row) ?? 0, value))
          }
        }
        const frame = {x: middle(columns), y: middle(rows)}
        // The glyph: the ink inside the frame (a filled icon's ground cut out of its disc), clear of the frame's edge.
        const reach = (cell.inside * cell.size * scale) / unit - (cell.cut ? 0 : 0.75)
        const glyphColumns = new Map<number, number>()
        const glyphRows = new Map<number, number>()
        for (let row = top; row < top + side; row++) {
          for (let column = left; column < left + side; column++) {
            if (Math.hypot(column + 0.5 - frame.x, row + 0.5 - frame.y) >= reach) continue
            const value = cell.cut ? 1 - coverage(column, row) : coverage(column, row)
            glyphColumns.set(column, Math.max(glyphColumns.get(column) ?? 0, value))
            glyphRows.set(row, Math.max(glyphRows.get(row) ?? 0, value))
          }
        }
        const glyph = {x: middle(glyphColumns), y: middle(glyphRows)}
        return {
          cell,
          frame: {x: (frame.x - left) / scale, y: (frame.y - top) / scale},
          glyph: {x: (glyph.x - left) / scale, y: (glyph.y - top) / scale},
        }
      })
    },
    [`data:image/png;base64,${shot.toString('base64')}`, cells, box, density] as const,
  )
}

/** How much the outline variant scales its glyph: from the badge's stroke to the ring's. */
const outlineScale = 2.25 / 2.75

for (const density of densities) {
  test(`framed glyphs are centred in their discs and rings, in pixels (${density}x)`, async ({browser, browserName}, info) => {
    test.skip(info.project.name.endsWith('-mobile'), 'the desktop projects cover both engines; each density is set here')
    const context = await browser.newContext({deviceScaleFactor: density, viewport: {width: 480, height: 200}})
    const target = await context.newPage()
    await target.setContent(await badgePage())
    const pitch = size + 12
    const cells: Cell[] = grounds.flatMap(({ink, ground}, g) =>
      (['icon', 'svg-icon'] as const).flatMap((kind, k) => {
        const row = (g * 2 + k) * 2
        const framedCells = framed.flatMap((name, n) =>
          variants.map((variant, v): Cell => ({
            name,
            kind,
            size,
            variant,
            ink,
            ground,
            x: 6 + (n * variants.length + v) * pitch,
            y: 6 + row * pitch,
            inside: insides[variant],
            cut: variant === 'filled',
          })),
        )
        const ringedCells = ringed.map((name, n): Cell => ({
          name,
          kind,
          size,
          ink,
          ground,
          x: 6 + n * pitch,
          y: 6 + (row + 1) * pitch,
          inside: insides.lucide,
          cut: false,
        }))
        return [...framedCells, ...ringedCells]
      }),
    )
    const measured = await measure(target, cells, density)
    await context.close()
    const failures: string[] = []
    const report: string[] = []
    for (const {cell, frame, glyph} of measured) {
      const drawn = drawnOffsets[cell.name] ?? {x: 0, y: 0}
      const scale = cell.variant === 'outline' ? outlineScale : 1
      const expected = {x: (drawn.x * scale * cell.size) / box, y: (drawn.y * scale * cell.size) / box}
      const off = {x: glyph.x - frame.x - expected.x, y: glyph.y - frame.y - expected.y}
      const label = `${cell.kind} ${cell.name}${cell.variant ? ` ${cell.variant}` : ''} ${cell.ink === grounds[0].ink ? 'light' : 'dark'}`
      report.push(`${label}: ${off.x.toFixed(2)}, ${off.y.toFixed(2)}`)
      const linuxSvgMask = browserName === 'webkit' && process.platform === 'linux' && density === 1 && cell.kind === 'svg-icon'
      const allowed = linuxSvgMask ? linuxWebKitSvgMaskTolerance : tolerance
      if (!(Math.abs(off.x) <= allowed && Math.abs(off.y) <= allowed)) {
        failures.push(`${label}: the glyph's box is ${off.x.toFixed(2)}, ${off.y.toFixed(2)} CSS px from where it is drawn in its frame`)
      }
    }
    if (process.env.BADGE_REPORT) console.log(info.project.name, density, JSON.stringify(report, null, 1))
    expect(failures).toEqual([])
  })
}
