import {expect, test, type Page} from '@playwright/test'
import {build} from 'vite'
import {fileURLToPath} from 'node:url'
import {defaultThemeTokens} from '@githubnext/projections-renderer-sdk/protocol'
import {openingRevealDepth} from '../src/constants.js'

/**
 * A renderer of one kit `DataTable`, or of groups of cards, opens on a changed row far down the page (`useOpeningReveal`) and glides across a
 * switch between Changes and All (`useScopeGlide`). The opening placed the view again whenever the page resized until
 * something else moved it, and a switch to Changes shrinks the page: mid-glide, it scrolled the table's own box (which
 * scrolls across, so down too) to the row the glide still drew where it was, and the row jumped to its new place in one
 * frame. A table too wide for its frame, whose box scrolls across from the start, is the box the opening scrolls first
 * however the glide draws its rows. A page of groups drawing only the scope's cards grows above the focused card on a
 * switch to All, and the opening scrolled the page itself to hold the card a fifth of the way down, mid-glide, so the
 * cards above it jumped. A switch the person sees ends the opening; a scope the host replays before the first paint
 * doesn't.
 */
const kit = fileURLToPath(new URL('../', import.meta.url))

/** How long the switch's frames are read for, ms: longer than the glide. */
const readMs = 1200
/** Pixels the row may move in one frame whatever its path, for rounding and a glide's fastest frames. */
const teleport = 24
/** Most of its whole path the row may move in one frame: further, it jumped. */
const stepShare = 0.25
/** The frame heights the opening is placed for on first load, and again as the frame resizes, CSS px. */
const short = 300
const tall = 400
/** A frame tall enough to show the whole of the trailing page's table in All, CSS px. */
const wholeTable = 2000
/** Gives every table box a fractional height, as a font's line height or a zoom can: `offsetHeight` rounds it. */
const fractionalTable = '.pk .pk-table-scroll { padding-bottom: 0.4px; }'
/** Scrollbars that take room, as on Windows and Linux, rather than overlaying the page. */
const classicScrollbars = '::-webkit-scrollbar { width: 12px; height: 12px; } ::-webkit-scrollbar-thumb { background: gray; }'

let built: Promise<string> | undefined
/** The page: the kit's styles and the default light theme's tokens, and `scope-opening-page.ts` bundled. */
function openingPage() {
  built ??= (async () => {
    const output = await build({
      root: kit,
      configFile: false,
      logLevel: 'warn',
      define: {'process.env.NODE_ENV': '"production"'},
      build: {
        write: false,
        minify: true,
        cssCodeSplit: false,
        lib: {entry: 'browser/scope-opening-page.ts', formats: ['iife'], name: 'scopeOpeningPage', fileName: () => 'opening.js'},
      },
    })
    const chunks = (Array.isArray(output) ? output : [output]).flatMap(result => ('output' in result ? result.output : []))
    const script = chunks.flatMap(chunk => (chunk.type === 'chunk' ? [chunk.code] : [])).join('\n')
    const css = chunks
      .flatMap(chunk => (chunk.type === 'asset' && chunk.fileName.endsWith('.css') ? [String(chunk.source)] : []))
      .join('\n')
    const variables = Object.entries(defaultThemeTokens('light'))
      .map(([name, value]) => `--projections-${name}: ${value};`)
      .join('\n')
    return `<!doctype html><html><head><meta name="viewport" content="width=device-width"><style>:root{${variables}} ${css}</style></head><body style="margin:0"><div id="root"></div><script>${script.replaceAll('</script', '<\\/script')}</script></body></html>`
  })()
  return built
}

/** Resolves once the page has painted a few frames: the opening waits for one, and places the view after it. */
async function settled(page: Page): Promise<void> {
  await page.evaluate(async () => {
    for (let frame = 0; frame < 4; frame++) {
      await new Promise(resolve => {
        requestAnimationFrame(resolve)
      })
    }
  })
}

/** Where the focused row's top is drawn in the viewport, CSS px. */
const rowTop = (page: Page) =>
  page.evaluate(() => document.querySelector('[data-entity-id="option:30"]')?.getBoundingClientRect().top ?? Number.NaN)

// `trailing` folds every row after its one shown row: on a switch to All, those rows fade in as the box grows over them.
for (const drawn of ['table', 'wide', 'trailing'] as const) {
  for (const fromChanges of [false, true]) {
    test(`rows gliding ${fromChanges ? 'to All' : 'to Changes'} remain visible in the ${drawn} table`, async ({page}) => {
      // Rows are read only where the frame shows them: the trailing table's last rows arrive far down it.
      if (drawn === 'trailing') await page.setViewportSize({width: page.viewportSize()?.width ?? 0, height: wholeTable})
      await page.setContent(await openingPage())
      await page.evaluate(({kind, scoped}) => globalThis.scopeOpening.show(scoped, true, kind), {kind: drawn, scoped: fromChanges})
      await settled(page)
      const result = await page.evaluate(
        async ({ms, wide, scoped}) => {
          const failures: {id: string; top: number; bottom: number; clipTop: number; clipBottom: number; painted: boolean}[] = []
          const scroll = document.querySelector('.pk-table-scroll')
          if (!scroll) throw new Error('The table has no scroll box')
          if (wide) scroll.scrollLeft = 100
          const left = scroll.scrollLeft
          const previous = new Set([...scroll.querySelectorAll('[data-entity-id]')].map(row => row.getAttribute('data-entity-id')))
          let samples = 0
          let verticalScroll = false
          let movedAcross = false
          let reading = true
          const record = () => {
            const clip = scroll.getBoundingClientRect()
            verticalScroll ||= scroll.scrollTop !== 0
            movedAcross ||= scroll.scrollLeft !== left
            // Every row, those the switch restores from a fold included: those fade in where rows still gliding pass over
            // them, so only a row both views draw must be the one painted at its middle.
            for (const row of scroll.querySelectorAll('[data-entity-id]')) {
              const restored = !previous.has(row.getAttribute('data-entity-id'))
              const box = row.getBoundingClientRect()
              if (box.top < 0 || box.bottom > innerHeight || box.height === 0 || Number(getComputedStyle(row).opacity) < 0.01) continue
              const visibleLeft = Math.max(box.left, clip.left, 0)
              const visibleRight = Math.min(box.right, clip.right, innerWidth)
              if (visibleRight <= visibleLeft) continue
              const x = (visibleLeft + visibleRight) / 2
              const atPoint = document.elementFromPoint(x, (box.top + box.bottom) / 2)
              const painted = restored || (!!atPoint && row.contains(atPoint))
              samples++
              if (box.top < clip.top - 1 || box.bottom > clip.bottom + 1 || !painted) {
                failures.push({
                  id: row.getAttribute('data-entity-id') ?? '',
                  top: box.top,
                  bottom: box.bottom,
                  clipTop: clip.top,
                  clipBottom: clip.bottom,
                  painted,
                })
              }
            }
            if (reading) requestAnimationFrame(record)
          }
          record()
          globalThis.scopeOpening.switchTo(!scoped)
          await new Promise(resolve => {
            setTimeout(resolve, ms)
          })
          reading = false
          return {failures, samples, verticalScroll, movedAcross, left}
        },
        {ms: readMs, wide: drawn === 'wide', scoped: fromChanges},
      )
      if (drawn === 'wide') expect(result.left, 'the wide table was scrolled across').toBeGreaterThan(0)
      expect(result.samples, 'rows were inspected during the switch').toBeGreaterThan(0)
      expect(result.failures, 'a visible row is never clipped by the table scroll box').toEqual([])
      expect(result.verticalScroll, 'the table never scrolls down').toBe(false)
      expect(result.movedAcross, 'the table keeps its horizontal scroll position').toBe(false)
    })
  }
}

test('content after a shrinking table stays below its moving rows', async ({page}) => {
  await page.setContent(await openingPage())
  await page.evaluate(() => globalThis.scopeOpening.show(false, true, 'table', true))
  await settled(page)
  const gaps = await page.evaluate(async ms => {
    const scroll = document.querySelector('.pk-table-scroll')
    const tail = document.querySelector('[data-entity-id="test:tail"]')
    if (!scroll || !tail) throw new Error('The table or its following content is missing')
    const result: number[] = []
    let reading = true
    const record = () => {
      result.push(tail.getBoundingClientRect().top - scroll.getBoundingClientRect().bottom)
      if (reading) requestAnimationFrame(record)
    }
    record()
    globalThis.scopeOpening.switchTo(true)
    await new Promise(resolve => {
      setTimeout(resolve, ms)
    })
    reading = false
    return result
  }, readMs)
  expect(gaps.length).toBeGreaterThan(2)
  expect(Math.min(...gaps), 'the following content never overlaps the table').toBeGreaterThanOrEqual(-1)
  expect(Math.max(...gaps), 'the following content never separates from the table').toBeLessThanOrEqual(1)
})

test('a table box of fractional height shrinks from exactly where it was, with the content after it', async ({page}) => {
  await page.setContent(await openingPage())
  await page.addStyleTag({content: fractionalTable})
  await page.evaluate(() => globalThis.scopeOpening.show(false, true, 'trailing', true))
  await settled(page)
  const frames = await page.evaluate(async ms => {
    const scroll = document.querySelector('.pk-table-scroll')
    const tail = document.querySelector('[data-entity-id="test:tail"]')
    if (!scroll || !tail) throw new Error('The table or its following content is missing')
    const was = scroll.getBoundingClientRect().height
    const result: {height: number; gap: number}[] = []
    let reading = true
    const record = () => {
      const box = scroll.getBoundingClientRect()
      result.push({height: box.height, gap: tail.getBoundingClientRect().top - box.bottom})
      if (reading) requestAnimationFrame(record)
    }
    globalThis.scopeOpening.switchTo(true)
    record()
    await new Promise(resolve => {
      setTimeout(resolve, ms)
    })
    reading = false
    return {was, result}
  }, readMs)
  expect(frames.was % 1, 'the box is drawn a fractional height').not.toBe(0)
  expect(frames.result[0]?.height, 'the glide starts the box at its old height').toBeCloseTo(frames.was, 1)
  const gaps = frames.result.map(frame => frame.gap)
  expect(Math.min(...gaps), 'the following content never overlaps the table').toBeGreaterThanOrEqual(-1)
  expect(Math.max(...gaps), 'the following content never separates from the table').toBeLessThanOrEqual(1)
})

test('a growing table keeps its columns: no vertical scrollbar narrows them mid-glide', async ({
  playwright,
  browserName,
  viewport,
  isMobile,
  hasTouch,
  deviceScaleFactor,
}) => {
  // Headless Chromium hides scrollbars, styled ones included, unless launched without that flag.
  const browser = await playwright[browserName].launch({ignoreDefaultArgs: ['--hide-scrollbars']})
  try {
    const page = await browser.newPage({viewport, isMobile, hasTouch, ...(deviceScaleFactor === undefined ? {} : {deviceScaleFactor})})
    await page.setContent(await openingPage())
    await page.addStyleTag({content: classicScrollbars})
    await page.evaluate(() => globalThis.scopeOpening.show(true, true, 'table'))
    await settled(page)
    const frames = await page.evaluate(async ms => {
      const scroll = document.querySelector('.pk-table-scroll')
      if (!scroll) throw new Error('The table has no scroll box')
      const result: {client: number; rows: number[]}[] = []
      let reading = true
      const record = () => {
        result.push({
          client: scroll.clientWidth,
          rows: [...scroll.querySelectorAll('[data-entity-id]')].map(row => row.getBoundingClientRect().width),
        })
        if (reading) requestAnimationFrame(record)
      }
      globalThis.scopeOpening.switchTo(false)
      record()
      await new Promise(resolve => {
        setTimeout(resolve, ms)
      })
      reading = false
      return result
    }, readMs)
    const last = frames.at(-1)
    expect(frames.length).toBeGreaterThan(2)
    expect(
      frames.map(frame => frame.client),
      "the box's width inside its scrollbars stays as the new view lays it out",
    ).toEqual(frames.map(() => last?.client))
    expect(new Set(frames.flatMap(frame => frame.rows)).size, 'every row keeps the width it lands at').toBe(1)
  } finally {
    await browser.close()
  }
})

test('reversing a table switch mid-glide keeps rows and following content together', async ({page}) => {
  await page.setContent(await openingPage())
  await page.evaluate(() => globalThis.scopeOpening.show(false, true, 'table', true))
  await settled(page)
  const frames = await page.evaluate(async ms => {
    const scroll = document.querySelector('.pk-table-scroll')
    const tail = document.querySelector('[data-entity-id="test:tail"]')
    const row = document.querySelector('[data-entity-id="option:30"]')
    if (!scroll || !tail || !row) throw new Error('The table, its row or following content is missing')
    const result: {top: number; gap: number}[] = []
    let reading = true
    const record = () => {
      result.push({top: row.getBoundingClientRect().top, gap: tail.getBoundingClientRect().top - scroll.getBoundingClientRect().bottom})
      if (reading) requestAnimationFrame(record)
    }
    record()
    globalThis.scopeOpening.switchTo(true)
    setTimeout(() => globalThis.scopeOpening.switchTo(false), 100)
    await new Promise(resolve => {
      setTimeout(resolve, ms)
    })
    reading = false
    return result
  }, readMs)
  const gaps = frames.map(frame => frame.gap)
  expect(Math.min(...gaps), 'the following content never overlaps the table').toBeGreaterThanOrEqual(-1)
  expect(Math.max(...gaps), 'the following content never separates from the table').toBeLessThanOrEqual(1)
  const steps = frames.slice(1).map((frame, index) => Math.abs(frame.top - (frames[index]?.top ?? frame.top)))
  const path = steps.reduce((sum, step) => sum + step, 0)
  expect(Math.max(...steps), 'the row does not jump when the switch is reversed').toBeLessThanOrEqual(Math.max(teleport, path * stepShare))
})

for (const drawn of ['table', 'wide'] as const) {
  const wide = drawn === 'wide'
  const kind = wide ? 'a table wide enough to scroll across' : 'a table'
  const focused = wide ? 'option:36' : 'option:30'
  test(`switching All to Changes glides the focused changed row of ${kind} from where it was, never jumping in one frame`, async ({
    page,
    isMobile,
  }) => {
    // At a phone's width the glide itself lands this wide table's row at once, opening or not: a separate glide issue.
    test.fixme(wide && isMobile, "the scope glide doesn't move a wide table's row on a phone")
    await page.setContent(await openingPage())
    await page.evaluate(table => globalThis.scopeOpening.show(false, true, table), drawn)
    if (wide) {
      expect(
        await page.evaluate(() => {
          const box = document.querySelector('.pk-table-scroll')
          return box ? box.scrollWidth > box.clientWidth : false
        }),
        "the table's box scrolls across",
      ).toBe(true)
    }
    await settled(page)
    expect(await page.evaluate(() => document.scrollingElement?.scrollTop), 'the page opens scrolled down to the row').toBeGreaterThan(0)
    // Every frame from the one before the switch until the glide is long over: where the row is, and how far the table's
    // own box is scrolled down.
    const frames = await page.evaluate(
      async ({ms, id}) => {
        const read: {top: number; table: number}[] = []
        let reading = true
        const record = () => {
          const row = document.querySelector(`[data-entity-id="${id}"]`)
          const table = document.querySelector('.pk-table-scroll')
          read.push({top: row?.getBoundingClientRect().top ?? Number.NaN, table: table?.scrollTop ?? Number.NaN})
          if (reading) requestAnimationFrame(record)
        }
        record()
        globalThis.scopeOpening.switchTo(true)
        await new Promise(resolve => {
          setTimeout(resolve, ms)
        })
        reading = false
        return read
      },
      {ms: readMs, id: focused},
    )
    expect(
      frames.map(frame => frame.table),
      "the table's box never scrolls down",
    ).toEqual(frames.map(() => 0))
    const steps = frames.slice(1).map((frame, index) => Math.abs(frame.top - (frames[index]?.top ?? frame.top)))
    const path = steps.reduce((sum, step) => sum + step, 0)
    const most = Math.max(teleport, path * stepShare)
    expect(Math.max(...steps), `no frame moves the row further than ${Math.round(most)} px`).toBeLessThanOrEqual(most)
  })
}

test("the host's scope replayed before the first paint leaves the opening to place the view, again as the frame resizes", async ({
  page,
}) => {
  const width = page.viewportSize()?.width ?? 0
  await page.setViewportSize({width, height: short})
  await page.setContent(await openingPage())
  // Opened in All, the host's Changes scope arriving before anything is painted: no switch anyone saw.
  await page.evaluate(() => globalThis.scopeOpening.show(true, true))
  await settled(page)
  expect(await rowTop(page), 'opened on the row, a fifth of the way down').toBeCloseTo(short * openingRevealDepth, 0)
  await page.setViewportSize({width, height: tall})
  await settled(page)
  expect(await rowTop(page), 'placed again for the taller frame').toBeCloseTo(tall * openingRevealDepth, 0)
})

test('switching Changes to All on a page of groups that grows above the focused changed card never scrolls the page mid-glide', async ({
  page,
}) => {
  await page.setContent(await openingPage())
  await page.evaluate(() => globalThis.scopeOpening.show(true, true, 'cards'))
  await settled(page)
  expect(await page.evaluate(() => document.scrollingElement?.scrollTop), 'the page opens scrolled down to the card').toBeGreaterThan(0)
  const frames = await page.evaluate(async ms => {
    const read: {focused: number; context: number; scroll: number}[] = []
    let reading = true
    const top = (id: string) => document.querySelector(`[data-entity-id="${id}"]`)?.getBoundingClientRect().top ?? Number.NaN
    const record = () => {
      read.push({focused: top('grammar:haskell'), context: top('language:haskell'), scroll: document.scrollingElement?.scrollTop ?? 0})
      if (reading) requestAnimationFrame(record)
    }
    record()
    globalThis.scopeOpening.switchTo(false)
    await new Promise(resolve => {
      setTimeout(resolve, ms)
    })
    reading = false
    return read
  }, readMs)
  expect(
    frames.map(frame => frame.scroll),
    'the page stays scrolled where it was',
  ).toEqual(frames.map(() => frames[0]?.scroll))
  const steps = (top: (frame: (typeof frames)[number]) => number) =>
    frames.slice(1).map((frame, index) => Math.abs(top(frame) - top(frames[index] ?? frame)))
  expect(Math.max(...steps(frame => frame.context)), 'the context card above stays where it was').toBeLessThanOrEqual(teleport)
  const glide = steps(frame => frame.focused)
  const most = Math.max(teleport, glide.reduce((sum, step) => sum + step, 0) * stepShare)
  expect(Math.max(...glide), `no frame moves the focused card further than ${Math.round(most)} px`).toBeLessThanOrEqual(most)
})
