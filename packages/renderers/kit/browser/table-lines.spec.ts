import {expect, test} from '@playwright/test'
import {build} from 'vite'
import {fileURLToPath} from 'node:url'
import {defaultThemeTokens} from '@githubnext/projections-renderer-sdk/protocol'
import {ringStylesheet} from '@githubnext/projections-renderer-sdk/rings'
import {tableLayerDepths, tableLinePrecedence} from '../src/table-layers.js'

/**
 * Where two of a table's lines meet or cross, the one drawn on top is the one `tableLinePrecedence` ranks higher, in
 * light and dark. Each crossing names the elements that draw its two lines; their kinds are read from the table as it
 * is drawn (each row's `--pk-table-row-lines`, a column's `--pk-table-column-lines`, the foot's layer), so the test
 * asks the list which should win, and the painted pixel says which did.
 */
const kit = fileURLToPath(new URL('../', import.meta.url))

const pages = new Map<string, Promise<string>>()
/** The table lines page: the kit's styles, the SDK's rings, the theme's tokens and color mode, and `table-lines-page.ts` bundled. */
function linesPage(colorMode: 'light' | 'dark') {
  const page =
    pages.get(colorMode) ??
    (async () => {
      const built = await build({
        root: kit,
        configFile: false,
        logLevel: 'warn',
        define: {'process.env.NODE_ENV': '"production"'},
        build: {
          write: false,
          minify: true,
          cssCodeSplit: false,
          lib: {entry: 'browser/table-lines-page.ts', formats: ['iife'], name: 'tableLinesPage', fileName: () => 'lines.js'},
        },
      })
      const chunks = (Array.isArray(built) ? built : [built]).flatMap(result => ('output' in result ? result.output : []))
      const script = chunks.flatMap(chunk => (chunk.type === 'chunk' ? [chunk.code] : [])).join('\n')
      const css = chunks
        .flatMap(chunk => (chunk.type === 'asset' && chunk.fileName.endsWith('.css') ? [String(chunk.source)] : []))
        .join('\n')
      const variables = Object.entries(defaultThemeTokens(colorMode))
        .map(([name, value]) => `--projections-${name}: ${value};`)
        .join('\n')
      return `<!doctype html><html data-color-mode="${colorMode}"><head><meta name="viewport" content="width=device-width, initial-scale=1"><style>:root{${variables}} body{margin:0;color-scheme:${colorMode}} ${css} ${ringStylesheet()}</style></head><body><div id="root"></div><script>${script.replaceAll('</script', '<\\/script')}</script></body></html>`
    })()
  pages.set(colorMode, page)
  return page
}

/** One line at a crossing: the layer of its kind, and the color it paints, composited over what it is drawn on. */
interface Line {
  z: number
  rgb: number[]
}

/** Two lines that meet at one pixel (CSS px), and what the crossing is. */
interface Crossing {
  what: string
  x: number
  y: number
  lines: [Line, Line]
}

/** The page's crossings, each with its two lines' kinds and colors, read from the tables as drawn. */
function crossings(): Crossing[] {
  const canvas = document.createElement('canvas')
  canvas.width = 1
  canvas.height = 1
  const context = canvas.getContext('2d', {willReadFrequently: true})
  if (!context) throw new Error('No canvas')
  /** `color` painted over `under`, as the screen shows it. */
  const painted = (color: string, under: string) => {
    context.clearRect(0, 0, 1, 1)
    for (const fill of [under, color]) {
      context.fillStyle = fill
      context.fillRect(0, 0, 1, 1)
    }
    return Array.from(context.getImageData(0, 0, 1, 1).data.slice(0, 3))
  }
  const number = (element: Element, property: string, pseudo?: string) =>
    Number(getComputedStyle(element, pseudo).getPropertyValue(property).trim())
  const table = (key: string) => {
    const holder = document.querySelector(`[data-lines-table="${key}"]`)
    const grid = holder?.querySelector('.pk-table')
    if (!grid) throw new Error(`No ${key} table`)
    return grid
  }
  const row = (key: string, id: string | null) => {
    const found = [...table(key).querySelectorAll(':scope > .pk-table-row')].find(each => each.getAttribute('data-entity-id') === id)
    if (!found) throw new Error(`No row ${id ?? 'heading'} in ${key}`)
    return found
  }
  const surface = (element: Element) => getComputedStyle(element).getPropertyValue('--pk-table-surface').trim()
  // A row's own top or bottom line, in its kind.
  const rowLine = (element: Element, side: 'Top' | 'Bottom'): Line => ({
    z: number(element, '--pk-table-row-lines'),
    rgb: painted(getComputedStyle(element)[`border${side}Color`], surface(element)),
  })
  const foot = (key: string): Line => {
    const last = table(key).lastElementChild
    if (!last) throw new Error(`The ${key} table has no rows`)
    return {
      z: number(table(key), 'z-index', '::after'),
      rgb: painted(getComputedStyle(table(key), '::after').borderBottomColor, surface(last)),
    }
  }
  // A row's cell in the tinted column (2) or the divider's column (3), and its column's lines.
  const cell = (element: Element, index: number) => {
    const found = element.children.item(index)
    if (!found) throw new Error('No such cell')
    return found
  }
  const column = (element: Element, index: number): Line => {
    const own = cell(element, index)
    const color = getComputedStyle(own)
      .getPropertyValue(index === 3 ? '--pk-table-edge' : '--pk-table-hairline')
      .trim()
    return {z: number(own, '--pk-table-column-lines'), rgb: painted(color, surface(element))}
  }
  const box = (element: Element) => element.getBoundingClientRect()
  // Across a row's line: in its middle column, away from the columns' own lines.
  const across = (element: Element) => {
    const middle = box(cell(element, 1))
    return middle.left + middle.width / 2
  }
  const head = (key: string) => row(key, null)
  // A ringed row's ring, an outline inside its edge, in the row's own layer while ringed.
  const ring = (element: Element): Line => ({
    z: number(element, '--pk-table-row-z'),
    rgb: painted(getComputedStyle(element).outlineColor, surface(element)),
  })
  const crossing = (what: string, x: number, y: number, lines: [Line, Line]): Crossing => ({what, x, y, lines})
  const top = (element: Element) => box(element).top + 0.5
  const bottom = (element: Element) => box(element).bottom - 0.5
  const start = (element: Element, index: number) => box(cell(element, index)).left + 0.5

  const [alpha, bravo] = [row('lines', 'alpha'), row('lines', 'bravo')]
  const ringed = row('ringed', 'ringed')
  const [added, steady, changed, removed] = [
    row('changes', 'added'),
    row('changes', 'steady'),
    row('changes', 'changed'),
    row('changes', 'removed'),
  ]
  const [first, last] = [row('held', 'first'), row('held', 'last')]
  const [renamedFirst, renamedLast] = [row('renamed', 'first'), row('renamed', 'last')]
  return [
    crossing("row rule meets the heading's rule", across(alpha), top(alpha), [rowLine(alpha, 'Top'), rowLine(head('lines'), 'Bottom')]),
    crossing("a ring meets the heading's rule", across(ringed), top(ringed), [ring(ringed), rowLine(head('ringed'), 'Bottom')]),
    crossing("row rule meets the frame's foot", across(bravo), bottom(bravo), [rowLine(bravo, 'Bottom'), foot('lines')]),
    crossing('column hairline crosses a row rule', start(bravo, 2), top(bravo), [column(bravo, 2), rowLine(bravo, 'Top')]),
    crossing("column hairline crosses the heading's rule", start(alpha, 2), top(alpha), [
      column(alpha, 2),
      rowLine(head('lines'), 'Bottom'),
    ]),
    crossing("column hairline crosses the frame's foot", start(bravo, 2), bottom(bravo), [column(bravo, 2), foot('lines')]),
    crossing('divider crosses a row rule', start(bravo, 3), top(bravo), [column(bravo, 3), rowLine(bravo, 'Top')]),
    crossing("divider meets a tinted column's end hairline", start(alpha, 3), box(alpha).top + box(alpha).height / 2, [
      column(alpha, 3),
      column(alpha, 2),
    ]),
    crossing("change's hue meets the heading's rule", across(added), top(added), [
      rowLine(added, 'Top'),
      rowLine(head('changes'), 'Bottom'),
    ]),
    crossing("change's hue meets a row rule", across(steady), top(steady), [rowLine(added, 'Bottom'), rowLine(steady, 'Top')]),
    crossing('held change meets a row rule', across(changed), top(changed), [rowLine(changed, 'Top'), rowLine(steady, 'Bottom')]),
    crossing("change's hue meets a held change", across(removed), top(removed), [rowLine(removed, 'Top'), rowLine(changed, 'Bottom')]),
    crossing("change's hue meets the frame's foot", across(removed), bottom(removed), [rowLine(removed, 'Bottom'), foot('changes')]),
    crossing("column hairline crosses a change's hue", start(steady, 2), top(steady), [column(steady, 2), rowLine(added, 'Bottom')]),
    crossing('column hairline crosses a held change', start(steady, 2), bottom(steady), [column(steady, 2), rowLine(changed, 'Top')]),
    crossing("divider crosses a change's hue", start(steady, 3), top(steady), [column(steady, 3), rowLine(added, 'Bottom')]),
    crossing("held change meets the heading's rule", across(first), top(first), [rowLine(first, 'Top'), rowLine(head('held'), 'Bottom')]),
    crossing("held change meets the frame's foot", across(last), bottom(last), [rowLine(last, 'Bottom'), foot('held')]),
    crossing("neutral holder meets the heading's rule", across(renamedFirst), top(renamedFirst), [
      rowLine(renamedFirst, 'Top'),
      rowLine(head('renamed'), 'Bottom'),
    ]),
    crossing("neutral holder meets the frame's foot", across(renamedLast), bottom(renamedLast), [
      rowLine(renamedLast, 'Bottom'),
      foot('renamed'),
    ]),
  ]
}

/** The device pixel at each crossing, decoded in the page from the screenshot's bytes. */
async function pixelsAt({png, points, scale}: {png: string; points: {x: number; y: number}[]; scale: number}) {
  const bytes = Uint8Array.from(atob(png), character => character.charCodeAt(0))
  const bitmap = await createImageBitmap(new Blob([bytes], {type: 'image/png'}))
  const canvas = new OffscreenCanvas(bitmap.width, bitmap.height)
  const context = canvas.getContext('2d')
  if (!context) throw new Error('No canvas')
  context.drawImage(bitmap, 0, 0)
  return points.map(({x, y}) => Array.from(context.getImageData(Math.floor(x * scale), Math.floor(y * scale), 1, 1).data.slice(0, 3)))
}

/** The kind of each layer of the lines' list, by its z-index. */
const kinds = new Map(tableLayerDepths(tableLinePrecedence).map(({name, z}) => [z, name]))

/** Colors closer than this are the same line to the eye: which one is on top says nothing. */
const sameColor = 24

const distance = (a: number[], b: number[]) => Math.hypot(...a.map((channel, index) => channel - (b[index] ?? 0)))

for (const colorMode of ['light', 'dark'] as const) {
  test(`${colorMode}: where two of a table's lines meet, the one the line precedence ranks higher is drawn on top`, async ({page}) => {
    await page.setContent(await linesPage(colorMode))
    // Asked of the page itself: its viewport decides the ratio on a phone.
    test.skip(
      !Number.isInteger(await page.evaluate(() => devicePixelRatio)),
      'At a fractional pixel ratio a one-pixel line is antialiased into the fills beside it, so its pixels say nothing about which line wins',
    )
    await page.evaluate(() => globalThis.showLines())
    await page.evaluate(() => document.fonts.ready)
    const found = await page.evaluate(crossings)
    const ringed = found.find(({what}) => what.startsWith('a ring'))
    expect(kinds.get(ringed?.lines[0].z ?? Number.NaN), 'the selected row is layered as ringed').toBe('ring')
    const scale = await page.evaluate(() => devicePixelRatio)
    const png = (await page.screenshot({fullPage: true, scale: 'device'})).toString('base64')
    const pixels = await page.evaluate(pixelsAt, {png, points: found, scale})
    const failures: string[] = []
    const decided = new Set<string>()
    found.forEach(({what, lines}, index) => {
      const [a, b] = lines
      const [kindA, kindB] = [kinds.get(a.z), kinds.get(b.z)]
      const pair = `${what} (${kindA} and ${kindB})`
      if (kindA === undefined || kindB === undefined) {
        failures.push(`${pair}: a line has no kind from the list (z ${a.z}, ${b.z})`)
        return
      }
      if (kindA === kindB) {
        failures.push(`${pair}: both lines are one kind, so the crossing tests nothing`)
        return
      }
      if (distance(a.rgb, b.rgb) < sameColor) return
      const pixel = pixels[index] ?? []
      const expected = a.z > b.z ? a : b
      const other = expected === a ? b : a
      if (distance(pixel, expected.rgb) >= distance(pixel, other.rgb)) {
        failures.push(
          `${pair}: expected ${kinds.get(expected.z)} (rgb ${expected.rgb.join(',')}) on top, painted rgb ${pixel.join(',')}, nearer ${kinds.get(other.z)} (rgb ${other.rgb.join(',')})`,
        )
      }
      decided.add(what)
    })
    expect(failures).toEqual([])
    // Every kind of line but the frame's top and a ring meets another here.
    const met = new Set(found.flatMap(({lines}) => lines.map(line => kinds.get(line.z))))
    const unmet = tableLinePrecedence.layers
      .map(layer => layer.name)
      .filter(name => !met.has(name) && name !== 'frame-top' && name !== 'ring')
    expect(unmet).toEqual([])
    // Every crossing whose two lines differ in color was decided by its pixel: none was skipped as indistinct.
    expect(decided.size, [...decided].join('; ')).toBeGreaterThanOrEqual(found.length - 1)
  })
}

/** The two pixels either side of where the `lines` table's tinted column meets its divider, and the two lines' colors. */
function boundary() {
  const canvas = document.createElement('canvas').getContext('2d', {willReadFrequently: true})
  if (!canvas) throw new Error('No canvas')
  const rgb = (color: string) => {
    canvas.clearRect(0, 0, 1, 1)
    canvas.fillStyle = color
    canvas.fillRect(0, 0, 1, 1)
    return Array.from(canvas.getImageData(0, 0, 1, 1).data.slice(0, 3))
  }
  const row = document.querySelector('[data-lines-table="lines"] [data-entity-id="alpha"]')
  const [tinted, divided] = [row?.children.item(2), row?.children.item(3)]
  if (!tinted || !divided) throw new Error('No tinted column beside a divider')
  const box = divided.getBoundingClientRect()
  const y = box.top + box.height / 2
  return {
    points: [
      {x: box.left - 0.5, y},
      {x: box.left + 0.5, y},
    ],
    hairline: rgb(getComputedStyle(tinted).getPropertyValue('--pk-table-hairline').trim()),
    divider: rgb(getComputedStyle(divided).getPropertyValue('--pk-table-edge').trim()),
  }
}

const depth = (name: string) => tableLayerDepths(tableLinePrecedence).find(layer => layer.name === name)?.z ?? Number.NaN

// One line draws the edge a tinted column shares with a divider: the kind that ranks higher. Swapping their ranks on
// the page swaps which one it is, so the CSS follows the list there rather than a fixed choice.
for (const colorMode of ['light', 'dark'] as const) {
  test(`${colorMode}: where a tinted column meets a divider, the higher-ranked line draws their edge`, async ({page}) => {
    await page.setContent(await linesPage(colorMode))
    // Asked of the page itself: its viewport decides the ratio on a phone.
    test.skip(
      !Number.isInteger(await page.evaluate(() => devicePixelRatio)),
      'At a fractional pixel ratio a one-pixel line is antialiased into the fills beside it, so its pixels say nothing about which line wins',
    )
    await page.evaluate(() => globalThis.showLines())
    const scale = await page.evaluate(() => devicePixelRatio)
    const sample = async () => {
      const {points, hairline, divider} = await page.evaluate(boundary)
      const png = (await page.screenshot({fullPage: true, scale: 'device'})).toString('base64')
      const [before, after] = await page.evaluate(pixelsAt, {png, points, scale})
      return {hairline, divider, before: before ?? [], after: after ?? []}
    }
    const ranked = await sample()
    expect(distance(ranked.after, ranked.divider), 'the divider draws the edge').toBeLessThan(sameColor)
    expect(distance(ranked.before, ranked.hairline), "the tinted column's end hairline gives way").toBeGreaterThanOrEqual(sameColor)

    await page.evaluate(
      ranks => {
        const root = document.querySelector<HTMLElement>('.pk')
        root?.style.setProperty('--pk-table-layer-divider', String(ranks.hairline))
        root?.style.setProperty('--pk-table-layer-column-hairline', String(ranks.divider))
      },
      {divider: depth('divider'), hairline: depth('column-hairline')},
    )
    const swapped = await sample()
    expect(distance(swapped.before, swapped.hairline), "swapped, the tinted column's end hairline draws the edge").toBeLessThan(sameColor)
    expect(distance(swapped.after, swapped.divider), 'swapped, the divider gives way').toBeGreaterThanOrEqual(sameColor)
  })
}
