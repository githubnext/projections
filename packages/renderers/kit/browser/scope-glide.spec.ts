import {expect, test, type Page} from '@playwright/test'
import {build} from 'vite'
import {fileURLToPath} from 'node:url'

/**
 * The page's glide across a switch between Changes and All (`useScopeGlide`) moves only what is its own: it waits for
 * every part still drawing the new scope, even one that starts as another finishes, stops under reduced motion, and
 * leaves a drawing that moves its own view (`ownViewChange`) to its own move.
 */
const kit = fileURLToPath(new URL('../', import.meta.url))

let built: Promise<string> | undefined
/** The page: `scope-glide-page.ts` bundled. */
function glidePage() {
  built ??= (async () => {
    const output = await build({
      root: kit,
      configFile: false,
      logLevel: 'warn',
      define: {'process.env.NODE_ENV': '"production"'},
      build: {
        write: false,
        minify: true,
        lib: {entry: 'browser/scope-glide-page.ts', formats: ['iife'], name: 'scopeGlidePage', fileName: () => 'glide.js'},
      },
    })
    const chunks = (Array.isArray(output) ? output : [output]).flatMap(result => ('output' in result ? result.output : []))
    const script = chunks.flatMap(chunk => (chunk.type === 'chunk' ? [chunk.code] : [])).join('\n')
    return `<!doctype html><html><body style="margin:0"><div id="root"></div><script>${script.replaceAll('</script', '<\\/script')}</script></body></html>`
  })()
  return built
}

/** The host switches to the Changes scope: the glide measures the page as its filter arrives. */
async function switchToChanges(page: Page) {
  await page.evaluate(() => globalThis.scopeGlide.send({type: 'filter', query: '', changesOnly: true, ids: null, scope: null}))
}

/** How many animations play on the element `id`, once a microtask has run: running, or stepped a frame at a time (paused). */
async function playing(page: Page, id: string): Promise<number> {
  return page.evaluate(async element => {
    await Promise.resolve()
    return (
      document
        .getElementById(element)
        ?.getAnimations()
        .filter(animation => animation.playState === 'running' || animation.playState === 'paused').length ?? 0
    )
  }, id)
}

test.beforeEach(async ({page}) => {
  await page.setContent(await glidePage())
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

test('the glide waits for a part that starts drawing the new scope as another finishes', async ({page}) => {
  await switchToChanges(page)
  await page.evaluate(() => globalThis.scopeGlide.render({scoped: true, reducedMotion: false, pending: {a: true, b: false}}))
  expect(await playing(page, 'block'), 'waits while a part draws the new scope').toBe(0)
  // In one commit, one part is done and the other starts.
  await page.evaluate(() => globalThis.scopeGlide.render({scoped: true, reducedMotion: false, pending: {a: false, b: true}}))
  expect(await playing(page, 'block'), 'still waits for the part that started').toBe(0)
  await page.evaluate(() => globalThis.scopeGlide.render({scoped: true, reducedMotion: false, pending: {a: false, b: false}}))
  expect(await playing(page, 'block'), 'glides once every part has drawn it').toBe(1)
})

test('reduced motion stops a glide under way, and one still waiting never starts', async ({page}) => {
  await switchToChanges(page)
  await page.evaluate(() => globalThis.scopeGlide.render({scoped: true, reducedMotion: false, pending: {a: false, b: false}}))
  expect(await playing(page, 'block'), 'glides').toBe(1)
  await page.evaluate(() => globalThis.scopeGlide.render({scoped: true, reducedMotion: true, pending: {a: false, b: false}}))
  expect(await playing(page, 'block'), 'stopped under reduced motion').toBe(0)
  // Back to All with motion, a part still drawing it, then reduced motion before it lands.
  await page.evaluate(() => globalThis.scopeGlide.render({scoped: true, reducedMotion: false, pending: {a: false, b: false}}))
  await page.evaluate(() => globalThis.scopeGlide.send({type: 'filter', query: '', changesOnly: false, ids: null, scope: null}))
  await page.evaluate(() => globalThis.scopeGlide.render({scoped: false, reducedMotion: false, pending: {a: true, b: false}}))
  await page.evaluate(() => globalThis.scopeGlide.render({scoped: false, reducedMotion: true, pending: {a: true, b: false}}))
  await page.evaluate(() => globalThis.scopeGlide.render({scoped: false, reducedMotion: true, pending: {a: false, b: false}}))
  expect(await playing(page, 'block'), 'lands at once').toBe(0)
})

test("the glide leaves a drawing's own move playing", async ({page}) => {
  await switchToChanges(page)
  await page.evaluate(() => globalThis.scopeGlide.render({scoped: true, reducedMotion: false, pending: {a: false, b: false}}))
  expect(await playing(page, 'block'), 'the page glides').toBe(1)
  expect(await playing(page, 'own'), 'the drawing moves its own view').toBe(1)
})

test('a scope that arrives before the page is first painted lands at once', async ({page}) => {
  // In one task, as a host replays its scope just after its first message: mounted, then switched, nothing painted.
  await page.evaluate(() => {
    globalThis.scopeGlide.remount({scoped: false, reducedMotion: false, pending: {a: false, b: false}})
    globalThis.scopeGlide.send({type: 'filter', query: '', changesOnly: true, ids: null, scope: null})
    globalThis.scopeGlide.render({scoped: true, reducedMotion: false, pending: {a: false, b: false}})
  })
  expect(await playing(page, 'block'), 'lands at once').toBe(0)
})

test('a block drawn at its own scale starts its glide where it was, not part of the way', async ({page}) => {
  const top = () => page.evaluate(() => document.getElementById('scaled')?.getBoundingClientRect().top ?? Number.NaN)
  const was = await top()
  await switchToChanges(page)
  // Read in the task that draws the new scope: a slow machine may draw frames of the glide before a later read.
  const started = await page.evaluate(() => {
    globalThis.scopeGlide.render({scoped: true, reducedMotion: false, pending: {a: false, b: false}})
    return document.getElementById('scaled')?.getBoundingClientRect().top ?? Number.NaN
  })
  expect(Math.abs(started - was), 'drawn where it was as the glide starts').toBeLessThan(2)
})

test('a glide starts where the block was and moves on a step a frame, however long a frame takes', async ({page}) => {
  // Read in the frames themselves: a test reading between frames would see however many more a slow machine drew.
  const {was, first, next} = await page.evaluate(async () => {
    const top = () => document.getElementById('block')?.getBoundingClientRect().top ?? Number.NaN
    const start = top()
    globalThis.scopeGlide.send({type: 'filter', query: '', changesOnly: true, ids: null, scope: null})
    globalThis.scopeGlide.render({scoped: true, reducedMotion: false, pending: {a: false, b: false}})
    const inFrame = () =>
      new Promise<number>(resolve => {
        requestAnimationFrame(() => {
          resolve(top())
        })
      })
    const drawn = await inFrame()
    // A frame 400 ms late, as on a busy machine, whose frame clock then leaps: on that clock the glide would be all but
    // over in the next frame; it goes on a step.
    await new Promise<void>(resolve => {
      setTimeout(() => {
        const until = performance.now() + 400
        while (performance.now() < until);
        resolve()
      })
    })
    return {was: start, first: drawn, next: await inFrame()}
  })
  expect(Math.abs(first - was), 'drawn where it was in its first frame').toBeLessThan(2)
  // The block goes 200 px up.
  expect(was - next, 'part of the way in the next frame').toBeLessThan(100)
})
