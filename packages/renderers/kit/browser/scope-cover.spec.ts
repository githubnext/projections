import {expect, test, type Page} from '@playwright/test'
import {build} from 'vite'
import {fileURLToPath} from 'node:url'
import {glideGhostLimit} from '../src/constants/glide-ghosts.js'
import {glideElementLimit} from '../src/constants/glide-blocks.js'

/**
 * The page glide across a switch between Changes and All (`useScopeGlide`) never draws one run of text over another, at
 * any moment of the glide, both ways: a row only one scope draws (arriving, or drawn leaving) is drawn only where no row
 * both scopes draw passes over it, and a note whose words the new scope wraps onto other lines is drawn again rather
 * than its words moving across each other. It measures where each row goes as the page is painted, after the kit's
 * layout fits have marked what the commit drew.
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
    const style = `.list { margin: 0; padding: 0 } .row { display: block; list-style: none; width: 300px; height: 30px; font: 16px/30px monospace } .fitted[data-tall], .grower[data-tall] { height: 60px } .note { margin: 0; font: 16px/20px monospace } .word { display: inline-block } .card { overflow: clip; margin-block-end: 12px } .next { overflow: clip; margin-block-start: 20px } .footed { display: flex; flex-direction: column; overflow: clip } .foot { margin-block-start: auto } .pinned { position: relative; overflow: clip; padding-block-end: 30px } .pin-box { position: absolute; inset: 0; display: flex; flex-direction: column } .pin { margin-block-start: auto } .list > :nth-child(even) { background: rgb(200, 200, 200) }`
    return `<!doctype html><html><head><style>${style}</style><script>${hold}</script></head><body style="margin:0"><div id="root"></div><script>${script.replaceAll('</script', '<\\/script')}</script></body></html>`
  })()
  return built
}

declare global {
  var holdFrames: boolean | undefined
  /** The animations of a glide a test replaces. */
  var firstGlide: Set<Animation> | undefined
}

/** The rows only All draws. */
const arriving = ['new-1', 'new-2', 'new-3']
/** How many moments of the glide are read, evenly spaced: several between each pair of its keyframes. */
const moments = 120
/** How far, CSS px, two runs of text may share the page across and down, and a row be from where it was: rounding. */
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
async function switchHeld(page: Page, scoped: boolean, far = 0, bare: boolean | 'own' = false): Promise<void> {
  await page.evaluate(
    ([to, notes, only]) => {
      globalThis.holdFrames = true
      globalThis.scopeCover.send({type: 'filter', query: '', changesOnly: to, ids: null, scope: null})
      globalThis.scopeCover.render(to, notes, only)
    },
    [scoped, far, bare] as const,
  )
}

/** A row's drawn part at one moment: its id, whether it is a copy drawn leaving, how present, and its stretches down. */
interface Read {
  id: string
  ghost: boolean
  opacity: number
  top: number
  bands: [number, number][]
}

/** A run of text drawn at one moment: its words, which text node draws it, and the part of it drawn, CSS px. */
interface Run {
  text: string
  node: number
  /** Left, top, right and bottom of what is drawn of it, inside every clip of it and of what holds it. */
  box: [number, number, number, number]
}

/**
 * Plays the glide to each of `moments` moments, both ends included, and reads every row then (where it is drawn on the
 * page, how present, and which stretches of its height its own clip and those of what holds it draw) and every run of
 * text drawn, as much of it as every clip lets through.
 */
async function readGlide(page: Page): Promise<{rows: Read[]; runs: Run[]}[]> {
  return page.evaluate(
    ({count, least}) => {
      const animations = document.getAnimations()
      const duration = Math.max(...animations.map(animation => Number(animation.effect?.getComputedTiming().duration ?? 0)))
      for (const animation of animations) animation.pause()
      const opacity = (element: Element) => {
        let value = 1
        for (let at: Element | null = element; at; at = at.parentElement) {
          const style = getComputedStyle(at)
          value *= style.visibility === 'hidden' ? 0 : Number(style.opacity)
        }
        return value
      }
      // The stretches down `element` draws, on the page, through its own clip and those of what holds it.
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
      const runs = (): Run[] => {
        const found: Run[] = []
        const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT)
        let node = 0
        for (let text = walker.nextNode(); text; text = walker.nextNode(), node += 1) {
          const holder = text.parentElement
          if (!holder || !text.textContent?.trim() || opacity(holder) <= least) continue
          const range = document.createRange()
          range.selectNodeContents(text)
          const drawnBands = bands(holder)
          for (const rect of range.getClientRects()) {
            for (const [top, bottom] of drawnBands) {
              const [a, b] = [Math.max(rect.top, top), Math.min(rect.bottom, bottom)]
              if (b - a > 0 && rect.width > 0) found.push({text: text.textContent.trim(), node, box: [rect.left, a, rect.right, b]})
            }
          }
        }
        return found
      }
      return Array.from({length: count + 1}, (_, index) => {
        for (const animation of animations) animation.currentTime = (index / count) * duration
        const rows = [...document.querySelectorAll('[data-entity-id]')].map(row => ({
          id: row.getAttribute('data-entity-id') ?? '',
          ghost: row.closest('[data-projections-glide-ghosts]') !== null,
          opacity: opacity(row),
          top: row.getBoundingClientRect().top,
          bands: bands(row),
        }))
        return {rows, runs: runs()}
      })
    },
    {count: moments, least: drawn},
  )
}

/** Each moment two runs of text from different text nodes are drawn over each other: which, when, and how far. */
function overlaps(glide: readonly {runs: Run[]}[]): string[] {
  return glide.flatMap(({runs}, moment) =>
    runs.flatMap((run, index) =>
      runs.slice(index + 1).flatMap(other => {
        if (other.node === run.node) return []
        const across = Math.min(run.box[2], other.box[2]) - Math.max(run.box[0], other.box[0])
        const down = Math.min(run.box[3], other.box[3]) - Math.max(run.box[1], other.box[1])
        if (across <= slack || down <= slack) return []
        return [`"${run.text}" over "${other.text}" by ${Math.round(across)} × ${Math.round(down)} px at moment ${moment}`]
      }),
    ),
  )
}

test('no run of text is drawn over another at any moment of a switch, either way: rows sliding past, words rewrapping', async ({page}) => {
  await switchHeld(page, true)
  const leaving = await readGlide(page)
  // The rows the list drops; the card below it drops one of its own.
  const ghosts = leaving[0]?.rows.filter(row => row.ghost && !['extra', 'pinned-extra', 'tail'].includes(row.id)) ?? []
  expect(
    ghosts.map(row => row.id),
    'the rows only All draws are drawn leaving',
  ).toEqual(arriving)
  // Drawn whole as the glide starts: wiped only where the rows below have been.
  for (const row of ghosts) expect(row.bands, `${row.id} starts whole`).toEqual([[row.top, row.top + 30]])
  expect(overlaps(leaving), 'switching to Changes').toEqual([])

  await page.evaluate(() => {
    for (const animation of document.getAnimations()) animation.finish()
    globalThis.holdFrames = false
  })
  await switchHeld(page, false)
  const coming = await readGlide(page)
  expect(overlaps(coming), 'switching to All').toEqual([])
  // Whole and present as it lands.
  for (const row of coming.at(-1)?.rows.filter(each => arriving.includes(each.id)) ?? []) {
    expect(row.bands, `${row.id} lands whole`).toEqual([[row.top, row.top + 30]])
    expect(row.opacity, `${row.id} lands present`).toBeCloseTo(1)
  }
  // The note's words, drawn again on their new lines, are all there as it lands.
  const words = new Set(coming.at(-1)?.runs.map(run => run.text))
  for (const word of ['alpha', 'beta', 'gamma', 'delta', 'epsilon', 'zeta']) expect(words.has(word), `${word} lands drawn`).toBe(true)
})

test('a glide starts each row where it was when a layout fit resizes a row above it after the commit, both ways', async ({page}) => {
  for (const scoped of [true, false]) {
    const was = await page.evaluate(() => document.querySelector('[data-entity-id="third"]')?.getBoundingClientRect().top ?? Number.NaN)
    await switchHeld(page, scoped)
    const [first] = await readGlide(page)
    const started = first?.rows.find(row => row.id === 'third' && !row.ghost)?.top ?? Number.NaN
    expect(Math.abs(started - was), `switching to ${scoped ? 'Changes' : 'All'}, drawn where it was as the glide starts`).toBeLessThan(
      slack,
    )
    await page.evaluate(() => {
      for (const animation of document.getAnimations()) animation.finish()
      globalThis.holdFrames = false
    })
  }
})

test('a glide draws again at most as many rewrapping blocks as it draws leaving, those in view first', async ({page}) => {
  // As many notes below the view as the limit, and the one in view: one too many.
  await page.evaluate(far => globalThis.scopeCover.render(false, far), glideGhostLimit)
  await switchHeld(page, true, glideGhostLimit)
  // Drawn copies only (a ghost's holder keeps hidden stand-ins for the blocks beside it), of notes drawn again, not the
  // one only All draws, which leaves.
  const inView = await page.evaluate(() =>
    [...document.querySelectorAll('[data-projections-glide-ghosts] .note')].flatMap(note =>
      note.getClientRects().length && !note.textContent.includes('omega') ? [note.getBoundingClientRect().top < innerHeight] : [],
    ),
  )
  expect(inView.length, 'as many as the limit are drawn again').toBe(glideGhostLimit)
  expect(inView.some(Boolean), 'the note in view is among them').toBe(true)
})

test("a note drawn again leaves in the old view's wrap with the marks the old view's layout fit gave it, both ways", async ({page}) => {
  for (const scoped of [true, false]) {
    await switchHeld(page, scoped)
    const marked = await page.evaluate(() => {
      const copy = [...document.querySelectorAll('[data-projections-glide-ghosts] .note .word')].find(
        word => word.getClientRects().length > 0 && word.textContent === 'alpha',
      )
      const live = [...document.querySelectorAll('.page .note .word')].find(word => word.textContent === 'alpha')
      return {copy: copy?.hasAttribute('data-marked'), live: live?.hasAttribute('data-marked')}
    })
    // All marks it: leaving All, the old wrap keeps the mark; leaving Changes, it has none.
    expect(marked, `switching to ${scoped ? 'Changes' : 'All'}`).toEqual({copy: scoped, live: !scoped})
    await page.evaluate(() => {
      for (const animation of document.getAnimations()) animation.finish()
      globalThis.holdFrames = false
    })
  }
})

test('a block covers only what it shows: not text its box clips, on the axes it clips, and past the measure limit its whole box', async ({
  page,
}) => {
  const ink = await page.evaluate(limit => {
    const clipped = document.createElement('div')
    clipped.style.cssText = 'width: 100px; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; font: 16px monospace'
    clipped.textContent = 'a_name_far_longer_than_the_column_it_is_drawn_in'
    // Clipped across only, as a group's label is, its line taller than its box: what reaches past it still shows.
    const label = document.createElement('div')
    label.style.cssText =
      'width: 100px; height: 10px; overflow-x: clip; overflow-y: visible; white-space: nowrap; font: 16px/30px monospace'
    label.textContent = 'a_label_far_longer_than_its_box'
    const many = document.createElement('div')
    for (let index = 0; index <= limit; index += 1) many.append(Object.assign(document.createElement('span'), {textContent: 'x '}))
    document.body.append(clipped, label, many)
    const native = globalThis.getComputedStyle
    let looked = 0
    globalThis.getComputedStyle = (element, pseudo) => {
      looked += 1
      return native(element, pseudo)
    }
    const [shown, all] = [globalThis.scopeCover.ink(clipped), globalThis.scopeCover.ink(many)]
    const across = globalThis.scopeCover.ink(label)
    globalThis.getComputedStyle = native
    return {
      shown: shown?.width,
      label: across && {width: across.width, height: across.height},
      all: all?.height,
      box: many.getBoundingClientRect().height,
      looked,
    }
  }, glideElementLimit)
  expect(ink.shown, 'as wide as the column, not the name').toBeLessThanOrEqual(100)
  expect(ink.label?.width, 'clipped across: as wide as its box').toBeLessThanOrEqual(100)
  expect(ink.label?.height, 'not clipped down: as tall as its line').toBeGreaterThan(10)
  expect(ink.looked, 'no more elements looked at than the measure looks at').toBeLessThanOrEqual(glideElementLimit + 2)
  expect(ink.all, 'past the limit, the whole box').toBeCloseTo(ink.box)
})

/** What `read` finds at each moment of a glide, `moments` of them evenly spaced, as `readGlide` takes them. */
async function eachMoment<T>(page: Page, read: () => T): Promise<T[]> {
  await page.evaluate(() => {
    for (const animation of document.getAnimations()) animation.pause()
  })
  const found: T[] = []
  for (let index = 0; index <= moments; index += 1) {
    await page.evaluate(share => {
      const animations = document.getAnimations()
      const duration = Math.max(...animations.map(animation => Number(animation.effect?.getComputedTiming().duration ?? 0)))
      for (const animation of animations) animation.currentTime = share * duration
    }, index / moments)
    found.push(await page.evaluate(read))
  }
  return found
}

test('the rows both views draw stay inside the card that clips them at every moment, as it shrinks or grows', async ({page}) => {
  for (const scoped of [true, false]) {
    await switchHeld(page, scoped)
    const outside = await eachMoment(page, () => {
      const card = document.querySelector('.page > .card')?.getBoundingClientRect()
      if (!card) return ['no card']
      return ['first', 'fitted', 'second', 'third', 'grower'].flatMap(id => {
        const row = document.querySelector(`.page [data-entity-id="${id}"]`)?.getBoundingClientRect()
        return row && (row.top < card.top - 1 || row.bottom > card.bottom + 1)
          ? [`${id} past the card by ${Math.round(row.bottom - card.bottom)} px`]
          : []
      })
    })
    const cut = outside.flatMap((found, moment) => found.map(what => `${what} at moment ${moment}`))
    expect(cut, `switching to ${scoped ? 'Changes' : 'All'}`).toEqual([])
    await page.evaluate(() => {
      for (const animation of document.getAnimations()) animation.finish()
      globalThis.holdFrames = false
    })
  }
})

test('a row the new view paints another stripe changes color as it glides, not as the new view is drawn', async ({page}) => {
  await switchHeld(page, true)
  await page.evaluate(() => {
    for (const animation of document.getAnimations()) animation.finish()
    globalThis.holdFrames = false
  })
  // In Changes, the second row is the list's third; in All, with three rows arriving above it, its sixth.
  await switchHeld(page, false)
  const colors = await eachMoment(
    page,
    () => getComputedStyle(document.querySelector('.page [data-entity-id="second"]') ?? document.body).backgroundColor,
  )
  // How opaque a computed color is: its fourth part (`rgba`) or what follows its slash (a blend's `oklab`).
  const alpha = (color: string | undefined) => Number(/(?:,\s*|\/\s*)([\d.e-]+)\)$/u.exec(color ?? '')?.[1] ?? 1)
  expect(alpha(colors[0]), 'as the old view painted it: clear').toBeLessThan(0.01)
  expect(colors.at(-1), 'as the new view paints it').toBe('rgb(200, 200, 200)')
  expect(new Set(colors.slice(1, -1)).size, 'blending between them').toBeGreaterThan(moments / 4)
})

test('a block covers by the parts it draws, not the gaps between them, and leaves what goes its own way to itself', async ({page}) => {
  const read = await page.evaluate(() => {
    const row = document.createElement('div')
    row.style.cssText = 'display: flex; justify-content: space-between; width: 600px; font: 16px monospace'
    const [left, right] = [document.createElement('span'), document.createElement('span')]
    left.textContent = 'name'
    right.textContent = 'status'
    row.append(left, right)
    document.body.append(row)
    const parts = globalThis.scopeCover.parts(row)
    return {parts: parts.map(part => part.width), apart: globalThis.scopeCover.parts(row, right).length}
  })
  expect(read.parts.length, 'its name and its status').toBe(2)
  for (const width of read.parts) expect(width, 'each as wide as its text').toBeLessThan(100)
  expect(read.apart, 'what goes its own way covers for itself').toBe(1)
})

test("what follows a card that eases its height, and a footer kept at a card's foot, start where they were, both ways", async ({page}) => {
  for (const scoped of [true, false]) {
    const top = (id: string) =>
      page.evaluate(each => document.querySelector(`.page [data-entity-id="${each}"]`)?.getBoundingClientRect().top ?? Number.NaN, id)
    const was = {next: await top('next'), foot: await top('foot'), pin: await top('pin')}
    await switchHeld(page, scoped)
    const [first] = await readGlide(page)
    for (const id of ['next', 'foot', 'pin'] as const) {
      const started = first?.rows.find(row => row.id === id && !row.ghost)?.top ?? Number.NaN
      expect(Math.abs(started - was[id]), `${id}, switching to ${scoped ? 'Changes' : 'All'}, starts where it was`).toBeLessThan(slack)
    }
    await page.evaluate(() => {
      for (const animation of document.getAnimations()) animation.finish()
      globalThis.holdFrames = false
    })
  }
})

test('a note drawn again that also drops a word is drawn as it was from the first moment', async ({page}) => {
  await switchHeld(page, true)
  const [first] = await readGlide(page)
  const words = new Set(first?.runs.map(run => run.text))
  for (const word of ['one', 'two', 'three', 'four', 'five', 'six']) {
    expect(words.has(word), `${word} drawn as the switch starts`).toBe(true)
  }
})

test('a switch that only repaints a row still blends its color, though nothing moves, arrives or leaves', async ({page}) => {
  await page.evaluate(() => globalThis.scopeCover.render(false, 0, true))
  await switchHeld(page, true, 0, true)
  const colors = await eachMoment(
    page,
    () => getComputedStyle(document.querySelector('[data-entity-id="solo"]') ?? document.body).backgroundColor,
  )
  expect(colors[0], 'not yet as the new view paints it').not.toBe('rgb(10, 20, 30)')
  expect(colors.at(-1), 'as the new view paints it').toBe('rgb(10, 20, 30)')
  expect(new Set(colors).size, 'blending between them').toBeGreaterThan(moments / 4)
})

test("a note that gains a word as it rewraps leaves without it, and keeps an inline style's !important through the switch", async ({
  page,
}) => {
  await page.evaluate(() => {
    const card = document.querySelector('.page > .card')
    if (card instanceof HTMLElement) card.style.setProperty('margin-block-end', '12px', 'important')
  })
  await switchHeld(page, true)
  await page.evaluate(() => {
    for (const animation of document.getAnimations()) animation.finish()
    globalThis.holdFrames = false
  })
  await switchHeld(page, false)
  const [first] = await readGlide(page)
  expect(new Set(first?.runs.map(run => run.text)).has('twelve'), 'the word only All draws, as the switch starts').toBe(false)
  const priority = await page.evaluate(() =>
    document.querySelector<HTMLElement>('.page > .card')?.style.getPropertyPriority('margin-block-end'),
  )
  expect(priority, "the card's own margin, still important").toBe('important')
})

test('a switch reversed before a rewrapping note turns draws the note from where its old wrap shows, never missing or drawn twice', async ({
  page,
}) => {
  await switchHeld(page, true)
  // A quarter of the way, before the notes turn to their new wraps: the switch is reversed there.
  await page.evaluate(() => {
    const animations = document.getAnimations()
    const duration = Math.max(...animations.map(animation => Number(animation.effect?.getComputedTiming().duration ?? 0)))
    for (const animation of animations) {
      animation.pause()
      animation.currentTime = duration / 4
    }
  })
  await page.evaluate(() => {
    globalThis.firstGlide = new Set(document.getAnimations())
  })
  await switchHeld(page, false)
  // What the first glide still draws leaving fades on its own clock; this reads the second glide's alone.
  await page.evaluate(() => {
    for (const animation of document.getAnimations()) if (globalThis.firstGlide?.has(animation)) animation.finish()
  })
  const glide = await readGlide(page)
  // Never a word over itself: the note drawn twice, as its old wrap and as itself.
  const doubled = overlaps(glide).filter(found => /^"([^"]+)" over "\1"/u.test(found))
  expect(doubled, 'switching back to All').toEqual([])
  // Both notes that rewrap draw each of their words at every moment, as one wrap or the other.
  const missing = glide.flatMap(({runs}, moment) =>
    ['alpha', 'gamma', 'epsilon'].flatMap(word => {
      const times = runs.filter(run => run.text === word).length
      return times < 2 ? [`${word} drawn ${times} times at moment ${moment}`] : []
    }),
  )
  expect(missing.slice(0, 6)).toEqual([])
})

test('a card that gains a last row starts as tall as it was, and one with an important margin moves nothing after it', async ({page}) => {
  const read = () =>
    page.evaluate(() => ({
      next: document.querySelector('.page [data-entity-id="next"]')?.getBoundingClientRect().top ?? Number.NaN,
      card: document.querySelector('.page > .card')?.getBoundingClientRect().bottom ?? Number.NaN,
      grower: document.querySelector('.page [data-entity-id="grower"]')?.getBoundingClientRect().bottom ?? Number.NaN,
    }))
  const started = async (scoped: boolean) => {
    const was = await read()
    await switchHeld(page, scoped)
    await page.evaluate(() => {
      for (const animation of document.getAnimations()) {
        animation.pause()
        animation.currentTime = 0
      }
    })
    const now = await read()
    await page.evaluate(() => {
      for (const animation of document.getAnimations()) animation.finish()
      globalThis.holdFrames = false
    })
    return {next: now.next - was.next, card: now.card - Math.max(was.card, now.grower)}
  }
  await started(true)
  // Switching to All, the card gains rows and, last, one only All draws: it starts at its foot as it was, or as far as
  // the last row both draw, taller in All, reaches.
  expect(Math.abs((await started(false)).card), "the card's foot, switching to All").toBeLessThan(slack)
  // An important end margin, which a glide's animation can't move: the card isn't eased, so nothing after it moves.
  await page.evaluate(() => {
    const card = document.querySelector('.page > .card')
    if (card instanceof HTMLElement) card.style.setProperty('margin-block-end', '12px', 'important')
  })
  for (const scoped of [true, false]) {
    expect(Math.abs((await started(scoped)).next), `the next card, switching to ${scoped ? 'Changes' : 'All'}`).toBeLessThan(slack)
  }
})

test('what a clipping cell cuts off covers nothing, and a block that moves itself keeps its own color change', async ({page}) => {
  const widths = await page.evaluate(() => {
    const cell = document.createElement('div')
    cell.style.cssText = 'width: 100px; overflow: hidden; white-space: nowrap; font: 16px monospace'
    const span = document.createElement('span')
    span.textContent = 'a_value_far_wider_than_the_cell_it_sits_in'
    cell.append(span)
    document.body.append(cell)
    return globalThis.scopeCover.moverWidths(cell, span)
  })
  expect(widths.length, 'the value covers').toBeGreaterThan(0)
  for (const width of widths) expect(width, 'only as wide as its cell shows it').toBeLessThanOrEqual(100)

  await page.evaluate(() => globalThis.scopeCover.render(false, 0, 'own'))
  await switchHeld(page, true, 0, 'own')
  const painted = await page.evaluate(() => document.querySelector('[data-entity-id="solo"]')?.getAnimations().length)
  expect(painted, 'no blend the kit draws over its own').toBe(0)
})

test('a switch reversed while a note fades from its old wrap draws the note from as present as it was', async ({page}) => {
  await switchHeld(page, true)
  // Partway through the old wraps' fade, before the turn: the switch is reversed there.
  const shown = await page.evaluate(() => {
    const animations = document.getAnimations()
    const duration = Math.max(...animations.map(animation => Number(animation.effect?.getComputedTiming().duration ?? 0)))
    const copy = [...document.querySelectorAll('[data-projections-glide-ghosts] p.note')].find(note => note.textContent.includes('alpha'))
    for (const animation of animations) animation.pause()
    for (let at = 0; at <= duration; at += duration / 200) {
      for (const animation of animations) animation.currentTime = at
      const opacity = copy ? Number(getComputedStyle(copy).opacity) : 1
      if (opacity < 0.7) return opacity
    }
    return 1
  })
  expect(shown, 'the old wrap fading').toBeLessThan(0.7)
  await switchHeld(page, false)
  const opacity = await page.evaluate(() => {
    const note = [...document.querySelectorAll('.page > p.note')].find(each => each.textContent.includes('alpha'))
    for (const animation of document.getAnimations()) {
      animation.pause()
      animation.currentTime = 0
    }
    return note ? Number(getComputedStyle(note).opacity) : Number.NaN
  })
  expect(Math.abs(opacity - shown), 'as present as its old wrap was').toBeLessThan(0.05)
})

test('a scroller a value slides through clips none of it, a frame that moves itself eases nothing, and a dimmed note resumes as present as it showed', async ({
  page,
}) => {
  // Clipped out of its scroller where it goes, though it slides through it from below: it covers on its way.
  const sliding = await page.evaluate(() => {
    const scroller = document.createElement('div')
    scroller.style.cssText = 'height: 40px; overflow: hidden; font: 16px/20px monospace'
    const value = document.createElement('div')
    value.style.cssText = 'margin-block-start: 60px'
    value.textContent = 'below the scroller'
    scroller.append(value)
    document.body.append(scroller)
    return globalThis.scopeCover.moverWidths(scroller, value, -40)
  })
  expect(sliding.length, 'it covers as it slides through the scroller').toBeGreaterThan(0)

  await page.evaluate(
    attribute => document.querySelector('.page > .footed')?.setAttribute(attribute, ''),
    'data-projections-own-view-change',
  )
  await switchHeld(page, true)
  const eased = await page.evaluate(() => document.querySelector('.page > .footed')?.getAnimations().length)
  expect(eased, 'a frame that moves itself, left to itself').toBe(0)
})

test('under a dimmed ancestor, a note reversed mid-fade resumes as present as its old wrap showed', async ({page}) => {
  // The page and everything on it drawn at half: the old wrap and the note share that dimming.
  await page.evaluate(() => document.getElementById('root')?.style.setProperty('opacity', '0.5'))
  await switchHeld(page, true)
  const shown = await page.evaluate(() => {
    const animations = document.getAnimations()
    const duration = Math.max(...animations.map(animation => Number(animation.effect?.getComputedTiming().duration ?? 0)))
    const copy = [...document.querySelectorAll('[data-projections-glide-ghosts] p.note')].find(note => note.textContent.includes('alpha'))
    for (const animation of animations) animation.pause()
    for (let at = 0; at <= duration; at += duration / 200) {
      for (const animation of animations) animation.currentTime = at
      const opacity = copy ? Number(getComputedStyle(copy).opacity) : 1
      if (opacity < 0.7) return opacity
    }
    return 1
  })
  expect(shown, 'the old wrap fading').toBeLessThan(0.7)
  await switchHeld(page, false)
  const opacity = await page.evaluate(() => {
    const note = [...document.querySelectorAll('.page > p.note')].find(each => each.textContent.includes('alpha'))
    for (const animation of document.getAnimations()) {
      animation.pause()
      animation.currentTime = 0
    }
    return note ? Number(getComputedStyle(note).opacity) : Number.NaN
  })
  expect(Math.abs(opacity - shown), 'as present as its old wrap showed').toBeLessThan(0.05)
})

test('a dimmed note reversed mid-fade resumes as present as its old wrap showed', async ({page}) => {
  await page.evaluate(() => {
    const note = [...document.querySelectorAll<HTMLElement>('.page > p.note')].find(each => each.textContent.includes('alpha'))
    if (note) note.style.opacity = '0.5'
  })
  await switchHeld(page, true)
  const shown = await page.evaluate(() => {
    const animations = document.getAnimations()
    const duration = Math.max(...animations.map(animation => Number(animation.effect?.getComputedTiming().duration ?? 0)))
    const copy = [...document.querySelectorAll('[data-projections-glide-ghosts] p.note')].find(note => note.textContent.includes('alpha'))
    for (const animation of animations) animation.pause()
    for (let at = 0; at <= duration; at += duration / 200) {
      for (const animation of animations) animation.currentTime = at
      const opacity = copy ? Number(getComputedStyle(copy).opacity) : 1
      if (opacity < 0.35) return opacity
    }
    return 1
  })
  expect(shown, 'the old wrap fading').toBeLessThan(0.35)
  await switchHeld(page, false)
  const opacity = await page.evaluate(() => {
    const note = [...document.querySelectorAll('.page > p.note')].find(each => each.textContent.includes('alpha'))
    for (const animation of document.getAnimations()) {
      animation.pause()
      animation.currentTime = 0
    }
    return note ? Number(getComputedStyle(note).opacity) : Number.NaN
  })
  expect(Math.abs(opacity - shown), 'as present as its old wrap showed').toBeLessThan(0.05)
})
