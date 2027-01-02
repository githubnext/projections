import {expect, test, type Frame, type Page} from '@playwright/test'
import {openStage} from '@githubnext/projections-renderer-testing/playwright'
import type {FilterPayload} from '@githubnext/projections-renderer-sdk/protocol'
import {harnessInspector} from '@githubnext/projections-renderer-harness/playwright'

/**
 * Switching a graph between the Changes scope and All moves the drawing from one layout to the other on the kit's view
 * change clock (`useViewChange`). These tests step that clock one frame at a time, in the real host frame, and read
 * every card and relationship drawn at each step: nothing in view may jump (the camera snapping to the new layout's
 * framing threw every card thousands of pixels in one frame, then slid them back), nothing may pop in or out, no
 * relationship's route may change shape in one frame (as the move starts or lands, say), and a card both scopes draw
 * stays where the person was looking.
 */

declare global {
  /** Drives the renderer frame's animation frames by hand (see `controlFrames`). */
  var frameClock: {manual: (on: boolean) => void; step: (ms: number) => void} | undefined
  /** What the drawing committed while a scope was laid out (the busy-scope test). */
  var scopeStates: {scope: string | null; busy: boolean; viewBox: string | null}[] | undefined
}

/** One animation frame, ms. */
const frameMs = 16
/** Steps read per switch once the new layout has arrived: more than the longest change takes (`viewChangeLongestMs`). */
const steps = 70
/** Least opacity read as visible, and most opacity a card or relationship may appear or vanish at. */
const visible = 0.2
/** How many times its even share of its whole path a step may move an element (the clock eases, see `viewChangeMix`). */
const evenShare = 3
/** Pixels a step may move an element besides its share, for rounding and the arrival scale. */
const slack = 3
/** Pixels an element may move in a single step when it moves in no other: further, it teleported. */
const teleport = 24
/** Least a card moves across a switch, px, for its arrival to be read. */
const travels = 40
/** Pixels a step may move a card that has come to rest, for rounding: a step further is part of its move. */
const resting = 0.01
/** Steps at the end of a card's move read as its arrival: about the change's last tenth of a second. */
const arrivalSteps = 6
/** Most of its fastest step a card may move in its arrival's steps on average: it slows down as it lands. */
const arrivalShare = 0.35
/** Most of its fastest step a card may move in its last step: it comes to a stop rather than landing at speed. */
const landingShare = 0.1
/** Points read along each relationship's route, evenly by length: where its shape is compared from frame to frame. */
const routeSamples = 24
/** Pixels a route may move in a step besides `routeSpike` times the most it moves in either step beside it. */
const routeSlack = 1
/** How many times the most a route moves in the steps either side of one it may move in that step: more, it jumped. */
const routeSpike = 1.5

/** Replaces the renderer frame's `requestAnimationFrame` with one stepped from the test when `manual`. */
async function controlFrames(page: Page): Promise<void> {
  await page.addInitScript(() => {
    if (globalThis.window === globalThis.top) return
    const native = globalThis.requestAnimationFrame.bind(globalThis)
    const nativeCancel = globalThis.cancelAnimationFrame.bind(globalThis)
    let manual = false
    let now = 0
    let next = 0
    const queue = new Map<number, FrameRequestCallback>()
    globalThis.frameClock = {
      manual(on) {
        manual = on
        now = performance.now()
        if (on) return
        // What waited for a frame while the clock was held gets the next real one.
        const callbacks = [...queue.values()]
        queue.clear()
        for (const callback of callbacks) native(callback)
      },
      step(ms) {
        now += ms
        const callbacks = [...queue.values()]
        queue.clear()
        for (const callback of callbacks) callback(now)
      },
    }
    globalThis.requestAnimationFrame = callback => {
      if (!manual) return native(callback)
      next += 1
      queue.set(next, callback)
      return -next
    }
    globalThis.cancelAnimationFrame = handle => {
      if (handle < 0) queue.delete(-handle)
      else nativeCancel(handle)
    }
  })
}

interface Drawn {
  x: number
  y: number
  width: number
  height: number
  opacity: number
  inView: boolean
  /** A relationship's route on screen: points evenly spaced along its line, by length. */
  route?: [number, number][]
}

/** Every card and relationship drawn: where it is on screen, how opaque, and whether any of it is in the graph's view. */
async function read(frame: Frame): Promise<Record<string, Drawn>> {
  return frame.evaluate(samples => {
    const scroller = document.querySelector('.graph-scroll')
    const view = scroller?.getBoundingClientRect()
    const drawn: Record<string, Drawn> = {}
    for (const element of document.querySelectorAll('svg.graph .graph-node, svg.graph .graph-link')) {
      const key =
        element.getAttribute('data-edge-key') ?? element.getAttribute('data-entity-id') ?? element.getAttribute('data-graph-synthetic')
      if (!key || !view) continue
      let opacity = 1
      for (let at: Element | null = element; at && at.tagName !== 'svg'; at = at.parentElement) {
        opacity *= Number(at.getAttribute('opacity') ?? 1)
      }
      const box = (element.querySelector('.node-surface, path') ?? element).getBoundingClientRect()
      const inView = box.right > view.left && box.left < view.right && box.bottom > view.top && box.top < view.bottom
      const kind = element.classList.contains('graph-link') ? 'relationship' : 'card'
      const shown: Drawn = {x: box.x, y: box.y, width: box.width, height: box.height, opacity, inView}
      const line = element.querySelector<SVGPathElement>('path[data-projections-edge="line"]')
      const screen = line?.getScreenCTM()
      if (kind === 'relationship' && line && screen) {
        const length = line.getTotalLength()
        shown.route = Array.from({length: samples + 1}, (_, index) => {
          const point = line.getPointAtLength((length * index) / samples).matrixTransform(screen)
          return [point.x, point.y]
        })
      }
      drawn[`${kind} ${key}`] = shown
    }
    return drawn
  }, routeSamples)
}

/** Resolves after two of the renderer frame's animation frames: whatever the last drawing scheduled has run. */
async function settle(frame: Frame): Promise<void> {
  await frame.evaluate(
    () =>
      new Promise<void>(resolve => {
        requestAnimationFrame(() => {
          requestAnimationFrame(() => {
            resolve()
          })
        })
      }),
  )
}

const viewBox = (frame: Frame) => frame.locator('svg.graph').getAttribute('viewBox')

/**
 * Resolves once the renderer draws `payload`'s scope laid out. The host's filter isn't awaited by anything (and in diff
 * mode a seek waits only for the host's next frames), while a new scope's layout arrives from the background: until it
 * does, the graph draws the old layout and is busy. Reading the view before then reads the old scope as the one at rest.
 */
async function scopeDrawn(frame: Frame, payload: FilterPayload): Promise<void> {
  const shell = frame.locator('.pk')
  if (payload.changesOnly) await expect(shell, 'the Changes scope is drawn').toHaveAttribute('data-scope', 'changes')
  else await expect(shell, 'the All scope is drawn').not.toHaveAttribute('data-scope', 'changes')
  await expect(frame.locator('.graph-scroll'), 'the scope is laid out').not.toHaveAttribute('aria-busy', 'true')
}

/**
 * The frames of one scope switch, starting with the one before it, the clock stepped by hand: once the view rests, or
 * at once (`rested` false), as a person who scrolls and picks a scope straight away.
 */
async function switchScope(page: Page, frame: Frame, payload: FilterPayload, rested = true): Promise<Record<string, Drawn>[]> {
  if (rested) await settle(frame)
  const frames = [await read(frame)]
  const laid = await viewBox(frame)
  await frame.evaluate(() => globalThis.frameClock?.manual(true))
  // Not awaited: the stage resolves once the renderer paints, which these steps drive.
  const sent = page.evaluate(filter => globalThis.projectionsStage.filter(filter), payload)
  // The new scope's layout arrives from the background, with the clock held: the change starts from its first frame.
  await expect.poll(() => viewBox(frame), 'the new scope is laid out').not.toBe(laid)
  frames.push(await read(frame))
  for (let index = 0; index < steps; index += 1) {
    await frame.evaluate(ms => globalThis.frameClock?.step(ms), frameMs)
    frames.push(await read(frame))
  }
  await frame.evaluate(() => globalThis.frameClock?.manual(false))
  await sent
  return frames
}

const distance = (a: Drawn, b: Drawn) =>
  Math.max(Math.abs(a.x - b.x), Math.abs(a.y - b.y), Math.abs(a.width - b.width), Math.abs(a.height - b.height))

/** What goes wrong across a switch's frames: an element in view that jumps, pops in or out, and whether any card stays. */
function problems(frames: readonly Record<string, Drawn>[]): {jumps: string[]; pops: string[]; still: string[]} {
  const jumps: string[] = []
  const pops: string[] = []
  const keys = new Set(frames.flatMap(drawn => Object.keys(drawn)))
  for (const key of keys) {
    const path = frames.map(drawn => drawn[key])
    // Its whole path, while visible: how far it moves from step to step, which the change spreads over its frames.
    const moves: {at: number; by: number}[] = []
    for (let index = 1; index < path.length; index += 1) {
      const was = path[index - 1],
        now = path[index]
      if (!was || !now) {
        const shown = was ?? now
        if (shown !== undefined && shown.inView && shown.opacity > visible) {
          pops.push(`${key} ${was ? 'vanishes' : 'appears'} at step ${index}`)
        }
        continue
      }
      if (now.opacity > visible && was.opacity > visible && (now.inView || was.inView)) moves.push({at: index, by: distance(was, now)})
    }
    const moving = moves.filter(move => move.by > slack)
    const total = moving.reduce((sum, move) => sum + move.by, 0)
    // Spread over the change's frames, no step moves it much further than another; one that moves only once moves little.
    const most = moving.length === 1 ? teleport : (evenShare * total) / moving.length + slack
    for (const move of moving) {
      if (move.by > most) jumps.push(`${key} moves ${Math.round(move.by)} px at step ${move.at}`)
    }
  }
  const [first, ...rest] = frames
  const last = frames.at(-1)
  // Cards in view before the switch that both scopes draw and whose corner never moves (all the cards of a graph share
  // the width its widest needs, so a scope's cards may be wider than another's).
  const corner = (a: Drawn, b: Drawn) => Math.max(Math.abs(a.x - b.x), Math.abs(a.y - b.y))
  const still = Object.entries(first ?? {})
    .filter(([key, drawn]) => key.startsWith('card ') && drawn.inView && last?.[key] !== undefined)
    .filter(([key, drawn]) => rest.every(other => other[key] !== undefined && corner(other[key], drawn) <= slack))
    .map(([key]) => key)
  return {jumps, pops, still}
}

/**
 * The cards that move across a switch (`travels`) and land in view at speed, with how far each moves in every step of
 * its move, px: those whose last steps (`arrivalSteps`) don't slow down (`arrivalShare` of its fastest step on average)
 * or whose very last step doesn't come to a stop (`landingShare`).
 */
function abruptArrivals(frames: readonly Record<string, Drawn>[]): {key: string; moves: number[]}[] {
  const abrupt: {key: string; moves: number[]}[] = []
  const keys = new Set(frames.flatMap(drawn => Object.keys(drawn).filter(key => key.startsWith('card '))))
  for (const key of keys) {
    const path = frames.map(drawn => drawn[key])
    // Only a card that lands in view: one that leaves it isn't seen to arrive.
    const landed = path.at(-1)
    if (!landed?.inView || landed.opacity <= visible) continue
    const moves = path.slice(1).map((now, index) => {
      const was = path[index]
      const shown = was && now && was.opacity > visible && now.opacity > visible && (was.inView || now.inView)
      return shown ? distance(was, now) : 0
    })
    if (moves.reduce((sum, step) => sum + step, 0) < travels) continue
    const end = moves.findLastIndex(step => step > resting)
    const arrival = moves.slice(Math.max(0, end - arrivalSteps + 1), end + 1)
    const fastest = Math.max(...moves)
    const average = arrival.reduce((sum, step) => sum + step, 0) / arrival.length
    if (average > arrivalShare * fastest || (arrival.at(-1) ?? 0) > landingShare * fastest) {
      abrupt.push({key, moves: moves.slice(0, end + 1)})
    }
  }
  return abrupt
}

/**
 * The relationships in view whose route jumps in a step: moves further (the farthest any point along it moves) than
 * `routeSpike` times the most it moves in the step before or after, and `routeSlack`. A route the move draws one way and
 * the view at rest another changes shape in one frame as the move starts or lands, however little its cards move then.
 */
function routeJumps(frames: readonly Record<string, Drawn>[]): string[] {
  const jumps: string[] = []
  const keys = new Set(frames.flatMap(drawn => Object.keys(drawn).filter(key => key.startsWith('relationship '))))
  for (const key of keys) {
    // How far it moves in each step, in view or not: a route just out of view moves on either side of one in view.
    const moves = frames.map((now, index) => {
      const [was, is] = [frames[index - 1]?.[key], now[key]]
      if (!was?.route || !is?.route || was.opacity <= visible || is.opacity <= visible) return 0
      const points = is.route
      return Math.max(...was.route.map(([x, y], at) => Math.hypot((points[at]?.[0] ?? x) - x, (points[at]?.[1] ?? y) - y)))
    })
    for (const [index, by] of moves.entries()) {
      const [was, is] = [frames[index - 1]?.[key], frames[index]?.[key]]
      const beside = Math.max(moves[index - 1] ?? 0, moves[index + 1] ?? 0)
      const seen = was?.inView === true || is?.inView === true
      if (seen && by > routeSlack + routeSpike * beside) jumps.push(`${key} jumps ${by.toFixed(1)} px at step ${index}`)
    }
  }
  return jumps
}

/** The cards still moving in a switch's last step: its steps ended before the change did. */
function stillMoving(frames: readonly Record<string, Drawn>[]): string[] {
  const [was, now] = frames.slice(-2)
  return Object.keys(now ?? {}).filter(key => {
    const before = was?.[key],
      after = now?.[key]
    return key.startsWith('card ') && before !== undefined && after !== undefined && distance(before, after) > resting
  })
}

const changes: FilterPayload = {query: '', changesOnly: true, ids: null, scope: null}
const all: FilterPayload = {query: '', changesOnly: false, ids: null, scope: null}

for (const scenario of [
  'graph/npm-bundler-migration',
  'graph/npm-mass-removal',
  'graph/platform-worker',
  'graph/service-platform',
  'graph/mass-removal',
]) {
  test(`${scenario}: switching between Changes and All moves every card and relationship on one clock, keeping the view, and slows each to a stop where it lands`, async ({
    page,
  }, info) => {
    test.skip(!info.project.name.startsWith('chromium'), 'Steps the animation clock frame by frame: one engine is enough.')
    test.setTimeout(120_000)
    await controlFrames(page)
    const size = page.viewportSize()
    const stage = await openStage(page, harnessInspector(), {
      scenario,
      comparisonMode: 'diff',
      ...(size ? {width: size.width, height: size.height} : {}),
    })
    await stage.filter(changes)
    await stage.seek(1)
    const frame = await (await page.locator('#stage-frame iframe').elementHandle()).contentFrame()
    if (!frame) throw new Error('no renderer frame')
    await scopeDrawn(frame, changes)
    for (const [name, payload] of [
      ['Changes to All', all],
      ['All to Changes', changes],
    ] as const) {
      const recorded = await switchScope(page, frame, payload)
      const {jumps, pops, still} = problems(recorded)
      expect(jumps, `${name}: elements in view that jump`).toEqual([])
      expect(pops, `${name}: elements in view that pop`).toEqual([])
      expect(routeJumps(recorded), `${name}: relationships whose route jumps`).toEqual([])
      expect(still.length, `${name}: a card in view that both scopes draw stays put`).toBeGreaterThan(0)
      expect(abruptArrivals(recorded), `${name}: cards that land at speed`).toEqual([])
      expect(stillMoving(recorded), `${name}: cards still moving once the steps end`).toEqual([])
    }
  })
}

test('with reduced motion, switching between Changes and All lands at once, keeping the card in view in place', async ({page}, info) => {
  test.skip(info.project.name !== 'chromium-desktop', 'Steps the animation clock frame by frame: one engine and size is enough.')
  test.setTimeout(120_000)
  await controlFrames(page)
  const size = page.viewportSize()
  const stage = await openStage(page, harnessInspector(), {
    scenario: 'graph/npm-mass-removal',
    comparisonMode: 'diff',
    reducedMotion: true,
    ...(size ? {width: size.width, height: size.height} : {}),
  })
  await stage.filter(changes)
  await stage.seek(1)
  const frame = await (await page.locator('#stage-frame iframe').elementHandle()).contentFrame()
  if (!frame) throw new Error('no renderer frame')
  await scopeDrawn(frame, changes)
  for (const [name, payload] of [
    ['Changes to All', all],
    ['All to Changes', changes],
  ] as const) {
    const frames = await switchScope(page, frame, payload)
    // No frame between the two views: each card is drawn where one view or the other puts it, fully opaque.
    const between = frames.flatMap(drawn => Object.entries(drawn).filter(([, card]) => card.opacity > 0 && card.opacity < 1))
    expect(
      between.map(([key]) => key),
      `${name}: nothing part-way faded`,
    ).toEqual([])
    expect(problems(frames).still.length, `${name}: a card in view that both scopes draw stays put`).toBeGreaterThan(0)
  }
})

test('from All fitted to the view, switching to Changes keeps the card in view in place and at its size', async ({page}, info) => {
  test.skip(info.project.name !== 'chromium-desktop', 'Steps the animation clock frame by frame: one engine and size is enough.')
  test.setTimeout(120_000)
  await controlFrames(page)
  const size = page.viewportSize()
  const stage = await openStage(page, harnessInspector(), {
    scenario: 'graph/npm-mass-removal',
    comparisonMode: 'diff',
    ...(size ? {width: size.width, height: size.height} : {}),
  })
  await stage.filter(all)
  await stage.seek(1)
  const frame = await (await page.locator('#stage-frame iframe').elementHandle()).contentFrame()
  if (!frame) throw new Error('no renderer frame')
  await scopeDrawn(frame, all)
  // Fitted, All draws its cards smaller than the Changes scope's fit would.
  await stage.action('zoom-fit')
  const frames = await switchScope(page, frame, changes)
  const {jumps, still} = problems(frames)
  expect(jumps, 'elements in view that jump').toEqual([])
  expect(still.length, 'a card in view that both scopes draw stays put').toBeGreaterThan(0)
  const [first, last] = [frames[0], frames.at(-1)]
  for (const key of still) {
    expect(last?.[key]?.height, `${key} keeps its size`).toBeCloseTo(first?.[key]?.height ?? 0, 0)
  }
  // Held below the Changes scope's fit, zooming out keeps the drawing's size rather than enlarging it to the fit.
  const scale = async () => Number(await frame.locator('svg.graph').getAttribute('data-scale'))
  const held = await scale()
  await stage.action('zoom-out')
  expect(await scale(), 'zooming out never enlarges the drawing').toBeLessThanOrEqual(held + 1e-6)
})

test('a scope picked straight after scrolling keeps the card scrolled to, not one the view showed before', async ({page}, info) => {
  test.skip(info.project.name !== 'chromium-desktop', 'Steps the animation clock frame by frame: one engine and size is enough.')
  test.setTimeout(120_000)
  await controlFrames(page)
  const size = page.viewportSize()
  const stage = await openStage(page, harnessInspector(), {
    scenario: 'graph/npm-bundler-migration',
    comparisonMode: 'diff',
    ...(size ? {width: size.width, height: size.height} : {}),
  })
  await stage.filter(changes)
  await stage.seek(1)
  const frame = await (await page.locator('#stage-frame iframe').elementHandle()).contentFrame()
  if (!frame) throw new Error('no renderer frame')
  await scopeDrawn(frame, changes)
  await switchScope(page, frame, all)
  await settle(frame)
  // A changed card out of view, scrolled to the view's centre, and the Changes scope asked for at once.
  const scrolledTo = await frame.evaluate(() => {
    const scroller = document.querySelector('.graph-scroll')
    if (!scroller) return null
    const view = scroller.getBoundingClientRect()
    const away = [...document.querySelectorAll('svg.graph .graph-node[data-change]:not(.graph-group)')].find(card => {
      const box = card.getBoundingClientRect()
      return box.bottom < view.top || box.top > view.bottom
    })
    if (!away) return null
    const box = away.getBoundingClientRect()
    scroller.scrollTop += box.top + box.height / 2 - (view.top + view.height / 2)
    return away.getAttribute('data-entity-id')
  })
  expect(scrolledTo, 'a changed card out of view to scroll to').not.toBeNull()
  const {still} = problems(await switchScope(page, frame, changes, false))
  expect(still, 'the card scrolled to stays put').toContain(`card ${scrolledTo}`)
})

test('until a new scope is laid out, the graph drawing the old layout is busy, and the new layout arrives not busy', async ({
  page,
}, info) => {
  test.skip(info.project.name !== 'chromium-desktop', 'Reads the drawing at every change: one engine and size is enough.')
  const size = page.viewportSize()
  const stage = await openStage(page, harnessInspector(), {
    scenario: 'graph/service-platform',
    comparisonMode: 'diff',
    ...(size ? {width: size.width, height: size.height} : {}),
  })
  const frame = await (await page.locator('#stage-frame iframe').elementHandle()).contentFrame()
  if (!frame) throw new Error('no renderer frame')
  await scopeDrawn(frame, all)
  // Every state the drawing commits while the Changes scope is sent and laid out: its scope, whether it is busy, its layout.
  await frame.evaluate(() => {
    const state = () => ({
      scope: document.querySelector('.pk')?.getAttribute('data-scope') ?? null,
      busy: document.querySelector('.graph-scroll')?.getAttribute('aria-busy') === 'true',
      viewBox: document.querySelector('svg.graph')?.getAttribute('viewBox') ?? null,
    })
    const states = [state()]
    globalThis.scopeStates = states
    new MutationObserver(() => {
      states.push(state())
    }).observe(document.body, {subtree: true, attributes: true, childList: true})
  })
  await stage.filter(changes)
  await scopeDrawn(frame, changes)
  const states = await frame.evaluate(() => globalThis.scopeStates ?? [])
  const [opening] = states
  const old = states.filter(state => state.scope === 'changes' && state.viewBox === opening?.viewBox)
  expect(old.length, 'the old layout is drawn while the Changes scope is laid out').toBeGreaterThan(0)
  expect(
    old.every(state => state.busy),
    'the old layout is drawn busy',
  ).toBe(true)
  const laid = states.find(state => state.viewBox !== opening?.viewBox)
  expect(laid?.scope, 'the new layout is the Changes scope').toBe('changes')
  expect(laid?.busy, 'the new layout is not busy').toBe(false)
})
