import {expect, test, type Page} from '@playwright/test'
import {build} from 'vite'
import {fileURLToPath} from 'node:url'

/**
 * The page glide across a switch between Changes and All (`useScopeGlide`) draws a row only one scope draws (arriving,
 * or drawn leaving) only where no row both scopes draw passes over it, at every moment of the glide, both ways; and it
 * measures where each row goes as the page is painted, after the kit's layout fits have marked what the commit drew.
 */
const kit = fileURLToPath(new URL('../', import.meta.url))

let built: Promise<string> | undefined
/** The page: `scope-cover-page.ts` bundled, and a frame clock the test can hold. */
function coverPage() {
  built ??= (async () => {
    const output = await build({
      root: kit,
      configFile: false,
      logLevel: 'warn',
      define: {'process.env.NODE_ENV': '"production"'},
      build: {
        write: false,
        minify: true,
        lib: {entry: 'browser/scope-cover-page.ts', formats: ['iife'], name: 'scopeCoverPage', fileName: () => 'cover.js'},
      },
    })
    const chunks = (Array.isArray(output) ? output : [output]).flatMap(result => ('output' in result ? result.output : []))
    const script = chunks.flatMap(chunk => (chunk.type === 'chunk' ? [chunk.code] : [])).join('\n')
    // Held, a frame callback waits for good: the test then plays the glide's animations itself.
    const hold = `const nativeFrame = requestAnimationFrame.bind(globalThis); globalThis.requestAnimationFrame = callback => (globalThis.holdFrames ? 0 : nativeFrame(callback))`
    const style = `.list { margin: 0; padding: 0 } .row { display: block; list-style: none; width: 300px; height: 30px; font: 16px/30px monospace } .fitted[data-tall] { height: 60px }`
    return `<!doctype html><html><head><style>${style}</style><script>${hold}</script></head><body style="margin:0"><div id="root"></div><script>${script.replaceAll('</script', '<\\/script')}</script></body></html>`
  })()
  return built
}

declare global {
  var holdFrames: boolean | undefined
}

/** The rows only All draws, and those both scopes draw. */
const arriving = ['new-1', 'new-2', 'new-3']
const staying = new Set(['first', 'fitted', 'second', 'third'])
/** How many moments of the glide are read, evenly spaced: several between each pair of its keyframes. */
const moments = 120
/** How far, CSS px, two rows' drawn parts may share the page's height: rounding. */
const slack = 1
/** Least opacity read as drawn. */
const drawn = 0.02

test.beforeEach(async ({page}) => {
  await page.setContent(await coverPage())
  // Painted, as a page is before the person switches its scope.
  await page.evaluate(
    () =>
      new Promise<void>(resolve => {
        requestAnimationFrame(() => {
          requestAnimationFrame(() => {
            resolve()
          })
        })
      }),
  )
})

/** Switches to the Changes scope (`scoped`) or All with the frame clock held: the glide is drawn, then waits. */
async function switchHeld(page: Page, scoped: boolean): Promise<void> {
  await page.evaluate(to => {
    globalThis.holdFrames = true
    globalThis.scopeCover.send({type: 'filter', query: '', changesOnly: to, ids: null, scope: null})
    globalThis.scopeCover.render(to)
  }, scoped)
}

/** A row's drawn part at one moment: its id, whether it is a copy drawn leaving, how present, and its stretches down. */
interface Read {
  id: string
  ghost: boolean
  opacity: number
  top: number
  bands: [number, number][]
}

/**
 * Plays the glide to each of `moments` moments, both ends included, and reads every row then: where it is drawn on the
 * page, how present, and which stretches of its height its own clip and those of what holds it draw.
 */
async function readGlide(page: Page): Promise<Read[][]> {
  return page.evaluate(count => {
    const animations = document.getAnimations()
    const duration = Math.max(...animations.map(animation => Number(animation.effect?.getComputedTiming().duration ?? 0)))
    for (const animation of animations) animation.pause()
    const opacity = (element: Element) => {
      let value = 1
      for (let at: Element | null = element; at; at = at.parentElement) value *= Number(getComputedStyle(at).opacity)
      return value
    }
    const bands = (element: Element): [number, number][] => {
      const box = element.getBoundingClientRect()
      let shown: [number, number][] = [[box.top, box.bottom]]
      for (let at: Element | null = element; at; at = at.parentElement) {
        const clip = getComputedStyle(at).clipPath
        if (!clip.startsWith('polygon')) continue
        const held = at.getBoundingClientRect()
        const ys = [...clip.matchAll(/-?[\d.]+%\s+(-?[\d.]+)%/gu)].map(match => Number(match[1]))
        const theirs: [number, number][] = []
        for (let index = 0; index + 3 < ys.length; index += 4) {
          const [top = 0, bottom = 0] = [ys[index], ys[index + 2]]
          if (bottom > top) theirs.push([held.top + (top / 100) * held.height, held.top + (bottom / 100) * held.height])
        }
        shown = shown.flatMap(([a, b]) =>
          theirs.flatMap(([c, d]): [number, number][] => (Math.min(b, d) > Math.max(a, c) ? [[Math.max(a, c), Math.min(b, d)]] : [])),
        )
      }
      return shown
    }
    return Array.from({length: count + 1}, (_, index) => {
      for (const animation of animations) animation.currentTime = (index / count) * duration
      return [...document.querySelectorAll('[data-entity-id]')].map(row => ({
        id: row.getAttribute('data-entity-id') ?? '',
        ghost: row.closest('[data-projections-glide-ghosts]') !== null,
        opacity: opacity(row),
        top: row.getBoundingClientRect().top,
        bands: bands(row),
      }))
    })
  }, moments)
}

/** Each moment a row only one scope draws is drawn where a row both draw is: which, when, and how far they share. */
function covered(glide: readonly Read[][]): string[] {
  return glide.flatMap((rows, moment) => {
    const shown = (row: Read) => row.opacity > drawn
    const passing = rows.filter(row => !row.ghost && staying.has(row.id) && shown(row))
    const coming = rows.filter(row => (row.ghost || arriving.includes(row.id)) && shown(row))
    return coming.flatMap(row =>
      passing.flatMap(mover => {
        const shared = Math.max(0, ...row.bands.flatMap(([a, b]) => mover.bands.map(([c, d]) => Math.min(b, d) - Math.max(a, c))))
        return shared > slack ? [`${row.id} under ${mover.id} by ${Math.round(shared)} px at moment ${moment}`] : []
      }),
    )
  })
}

test('a row that arrives or leaves is never drawn under one sliding past it, either way', async ({page}) => {
  await switchHeld(page, true)
  const leaving = await readGlide(page)
  const ghosts = leaving[0]?.filter(row => row.ghost) ?? []
  expect(
    ghosts.map(row => row.id),
    'the rows only All draws are drawn leaving',
  ).toEqual(arriving)
  // Drawn whole as the glide starts: wiped only where the rows below have been.
  for (const row of ghosts) expect(row.bands, `${row.id} starts whole`).toEqual([[row.top, row.top + 30]])
  expect(covered(leaving), 'switching to Changes').toEqual([])

  await page.evaluate(() => {
    for (const animation of document.getAnimations()) animation.finish()
    globalThis.holdFrames = false
  })
  await switchHeld(page, false)
  const coming = await readGlide(page)
  expect(covered(coming), 'switching to All').toEqual([])
  // Whole and present as it lands.
  for (const row of coming.at(-1)?.filter(each => arriving.includes(each.id)) ?? []) {
    expect(row.bands, `${row.id} lands whole`).toEqual([[row.top, row.top + 30]])
    expect(row.opacity, `${row.id} lands present`).toBeCloseTo(1)
  }
})

test('a glide starts each row where it was when a layout fit resizes a row above it after the commit, both ways', async ({page}) => {
  for (const scoped of [true, false]) {
    const was = await page.evaluate(() => document.querySelector('[data-entity-id="third"]')?.getBoundingClientRect().top ?? Number.NaN)
    await switchHeld(page, scoped)
    const [first] = await readGlide(page)
    const started = first?.find(row => row.id === 'third' && !row.ghost)?.top ?? Number.NaN
    expect(Math.abs(started - was), `switching to ${scoped ? 'Changes' : 'All'}, drawn where it was as the glide starts`).toBeLessThan(
      slack,
    )
    await page.evaluate(() => {
      for (const animation of document.getAnimations()) animation.finish()
      globalThis.holdFrames = false
    })
  }
})
