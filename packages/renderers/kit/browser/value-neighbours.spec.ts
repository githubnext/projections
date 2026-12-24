import {expect, test, type Page} from '@playwright/test'
import {build} from 'vite'
import {fileURLToPath} from 'node:url'
import {defaultThemeTokens} from '@githubnext/projections-renderer-sdk/protocol'

/**
 * An unchanged `ValueList` item draws the same parts in the diff as in each revision on its own, whatever its
 * neighbours: the diff-neutral check's comparison, made with the probe's samples. Its separator belongs to the
 * boundary between it and the next item (`holdsSeparator`), so an item last in one revision and followed in the diff
 * by a removed or added one keeps its parts.
 */
const kit = fileURLToPath(new URL('../', import.meta.url))
const probeScript = fileURLToPath(new URL('../../testing/dist/probe.js', import.meta.url))

let neighbourHtml: Promise<string> | undefined
/** The value neighbour page: the kit's styles and the default light theme's tokens, and its script bundled. */
function neighbourPage() {
  neighbourHtml ??= (async () => {
    const built = await build({
      root: kit,
      configFile: false,
      logLevel: 'warn',
      define: {'process.env.NODE_ENV': '"production"'},
      build: {
        write: false,
        minify: true,
        cssCodeSplit: false,
        lib: {entry: 'browser/value-neighbour-page.ts', formats: ['iife'], name: 'valueNeighbourPage', fileName: () => 'neighbours.js'},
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
  return neighbourHtml
}

interface Sample {
  id: string
  paint: string
  text: string
  across?: {paint: string; text: string}
}

type Change = 'added' | 'removed' | 'unchanged'

/** How each item looks across revisions, by its ID, as the diff-neutral check compares it: its painted parts and text. */
async function looks(target: Page, items: [string, Change][]): Promise<Map<string, string[]>> {
  await target.evaluate(shown => globalThis.showItems(shown), items)
  await target.evaluate(() => document.fonts.ready)
  const samples = await target.evaluate(
    () =>
      new Promise<Sample[]>((resolve, reject) => {
        const channel = new MessageChannel()
        channel.port1.addEventListener('message', ({data}: MessageEvent<{id: number; result?: Sample[]; error?: string}>) => {
          if (data.id !== 1) return
          if (data.error) reject(new Error(data.error))
          else resolve(data.result ?? [])
        })
        channel.port1.start()
        window.postMessage({projectionsProbe: 0, type: 'connect'}, '*', [channel.port2])
        channel.port1.postMessage({id: 1, call: 'samples'})
      }),
  )
  return new Map(
    samples.map(sample => {
      const {paint, text} = sample.across ?? sample
      return [sample.id, [...paint.split(';'), `text: ${text}`]]
    }),
  )
}

// Each diff, of the revisions before and after it: unchanged items beside removed and added ones, first, between, last.
const diffs: {name: string; diff: [string, Change][]}[] = [
  {
    name: 'an unchanged item before a removed one',
    diff: [
      ['accountId', 'unchanged'],
      ['displayName', 'unchanged'],
      ['sessionToken', 'removed'],
    ],
  },
  {
    name: 'a removed item before an unchanged one',
    diff: [
      ['accountId', 'unchanged'],
      ['sessionToken', 'removed'],
      ['displayName', 'unchanged'],
    ],
  },
  {
    name: 'a removed item first',
    diff: [
      ['sessionToken', 'removed'],
      ['accountId', 'unchanged'],
      ['displayName', 'unchanged'],
    ],
  },
  {
    name: 'an added item last',
    diff: [
      ['accountId', 'unchanged'],
      ['displayName', 'unchanged'],
      ['createdAt', 'added'],
    ],
  },
  {
    name: 'an added item between unchanged ones',
    diff: [
      ['accountId', 'unchanged'],
      ['createdAt', 'added'],
      ['displayName', 'unchanged'],
    ],
  },
  {
    name: 'an added item and a removed one last',
    diff: [
      ['accountId', 'unchanged'],
      ['createdAt', 'added'],
      ['sessionToken', 'removed'],
    ],
  },
]

/** A revision of a diff on its own: the items it has, every one unchanged. */
const revision = (diff: [string, Change][], gone: Change): [string, Change][] =>
  diff.flatMap(([name, change]) => (change === gone ? [] : [[name, 'unchanged'] as [string, Change]]))

for (const {name, diff} of diffs) {
  test(`an unchanged item draws the same parts in the diff as in each revision: ${name}`, async ({page: target}) => {
    await target.setContent(await neighbourPage())
    await target.addScriptTag({path: probeScript})
    const shown = await looks(target, diff)
    const unchanged = diff.filter(([, change]) => change === 'unchanged').map(([field]) => `field:${field}`)
    for (const [side, gone] of [
      ['before', 'added'],
      ['after', 'removed'],
    ] as const) {
      const alone = await looks(target, revision(diff, gone))
      for (const id of unchanged) expect(shown.get(id), `${id}, against ${side}`).toEqual(alone.get(id))
    }
  })
}

/**
 * How much of a struck value one strike row spans: the longest run of ink in any row of its screenshot, as a share of
 * its width. A strike that steps where a word set whole (`pk-unbreakable`) draws its own line spans only part of the
 * value in any one row.
 */
async function straightness(target: Page, selector: string): Promise<number> {
  const shot = await target.locator(selector).first().screenshot()
  return target.evaluate(async png => {
    const image = new Image()
    image.src = `data:image/png;base64,${png}`
    await image.decode()
    const canvas = document.createElement('canvas')
    canvas.width = image.width
    canvas.height = image.height
    const context = canvas.getContext('2d')
    if (!context) throw new Error('No 2D context')
    context.drawImage(image, 0, 0)
    const {data} = context.getImageData(0, 0, image.width, image.height)
    const ink = (x: number, y: number) => {
      const at = (y * image.width + x) * 4
      // How far its color is from the background's, the first pixel's.
      const away = [0, 1, 2].reduce((sum, channel) => sum + Math.abs((data[at + channel] ?? 0) - (data[channel] ?? 0)), 0)
      return away > 120
    }
    // A run may cross one pixel of a join: where the text's strike meets the one its last word (an inline block) draws
    // itself, at a fractional device pixel, each paints part of that pixel's column, which can read lighter than ink. A
    // strike on another row is a step of several pixels' rows, and still ends the run.
    let longest = 0
    for (let y = 0; y < image.height; y++) {
      let run = 0
      for (let x = 0; x < image.width; x++) {
        const joined = !ink(x, y) && x > 0 && x + 1 < image.width && ink(x - 1, y) && ink(x + 1, y)
        run = ink(x, y) || joined ? run + 1 : 0
        longest = Math.max(longest, run)
      }
    }
    return longest / image.width
  }, shot.toString('base64'))
}

for (const font of ['code', 'text'] as const) {
  for (const [name, diff] of [
    [
      'last',
      [
        ['accountId', 'unchanged'],
        ['displayName', 'unchanged'],
        ['sessionToken', 'removed'],
      ],
    ],
    [
      'between unchanged ones',
      [
        ['accountId', 'unchanged'],
        ['sessionToken', 'removed'],
        ['displayName', 'unchanged'],
      ],
    ],
  ] as const) {
    test(`a removed item's strike is one straight line across it, its last word too (${font}, ${name})`, async ({page: target}) => {
      await target.setContent(await neighbourPage())
      await target.evaluate(
        ([shown, set]) =>
          globalThis.showItems(
            shown.map(([field, change]) => [field, change]),
            set,
          ),
        [diff, font] as const,
      )
      await target.evaluate(() => document.fonts.ready)
      // The struck value, its sign left out: one row of its strike runs across nearly all of it.
      const value = font === 'code' ? 'del.pk-value-mark > [data-projections-identifier]' : 'del.pk-value-mark > .pk-breakable'
      expect(await straightness(target, value)).toBeGreaterThan(0.8)
    })
  }
}

test('struck code is the size of the code beside it in a box whose text is code already (`pk-type-code`)', async ({page: target}) => {
  await target.setContent(await neighbourPage())
  await target.evaluate(() =>
    globalThis.showItems(
      [
        ['accountId', 'unchanged'],
        ['sessionToken', 'removed'],
        ['createdAt', 'added'],
      ],
      'code',
      true,
    ),
  )
  await target.evaluate(() => document.fonts.ready)
  const sizes = await target.evaluate(() => {
    const size = (selector: string) => {
      const found = document.querySelector(`.pk-type-code ${selector}`)
      if (!found) throw new Error(`No ${selector}`)
      return getComputedStyle(found).fontSize
    }
    return {
      struck: size('del.pk-value-mark > .pk-code-value'),
      code: size('.pk-value-text > .pk-code-value, button > .pk-code-value'),
      removedSign: size('del.pk-value-mark > .pk-value-sign'),
      addedSign: size('ins.pk-value-mark > .pk-value-sign'),
    }
  })
  expect(sizes.struck).toBe(sizes.code)
  expect(sizes.removedSign).toBe(sizes.addedSign)
})
