import {expect, test, type Frame, type Page} from '@playwright/test'
import {openStage} from '@githubnext/projections-renderer-testing/playwright'
import type {FilterPayload} from '@githubnext/projections-renderer-sdk/protocol'
import {harnessInspector} from '@githubnext/projections-renderer-harness/playwright'

/**
 * Switching the API view between the Changes scope and All never draws one run of text over another: not rows sliding
 * past rows that arrive or leave, and not a signature whose column the new scope draws narrower, whose words wrap onto
 * other lines. Each switch is stepped one frame at a time on the renderer frame's clock, in the real host frame, at a
 * desktop and a phone width, and every run of text drawn is read in every frame, as much of it as its clips let through.
 */

declare global {
  /** Drives the renderer frame's animation frames by hand (see `controlFrames`). */
  var frameClock: {manual: (on: boolean) => void; step: (ms: number) => void; waiting: () => number} | undefined
}

/** One animation frame, ms. */
const frameMs = 16
/** Frames read per switch: more than the longest change takes (`viewChangeLongestMs`). */
const steps = 70
/** Least opacity read as drawn. */
const drawn = 0.05
/** How far, CSS px, two runs may share the page across and down: rounding. */
const slack = 2
/** Widths the view is read at, CSS px: a desktop and a phone. */
const widths = [1280, 390] as const
/** How tall the frame is at each width, CSS px. */
const heights = {1280: 800, 390: 844} as const
const changes: FilterPayload = {query: '', changesOnly: true, ids: null, scope: null}
const everything: FilterPayload = {query: '', changesOnly: false, ids: null, scope: null}

/** Replaces the renderer frame's `requestAnimationFrame` with one stepped from the test while `manual`. */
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
      waiting: () => queue.size,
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

/**
 * The runs of text drawn over each other in the frame now: each pair from different text nodes whose drawn parts (inside
 * every clip of them and of what holds them, and visible) share more than `slack` across and down, as their words.
 */
function overlapping(frame: Frame): Promise<string[]> {
  return frame.evaluate(
    ({least, rounding}) => {
      type Rect = [number, number, number, number]
      const unbounded: Rect = [-Infinity, -Infinity, Infinity, Infinity]
      const meet = (regions: Rect[], [l, t, r, b]: Rect): Rect[] =>
        regions.flatMap(([a, c, d, e]): Rect[] => {
          const met: Rect = [Math.max(a, l), Math.max(c, t), Math.min(d, r), Math.min(e, b)]
          return met[0] < met[2] && met[1] < met[3] ? [met] : []
        })
      const opacities = new Map<Element, number>()
      const opacity = (element: Element | null): number => {
        if (!element) return 1
        const known = opacities.get(element)
        if (known !== undefined) return known
        const style = getComputedStyle(element)
        const value = (style.visibility === 'hidden' ? 0 : Number(style.opacity)) * opacity(element.parentElement)
        opacities.set(element, value)
        return value
      }
      // Where each element draws: inside its overflow clip, its `clip-path` (an inset, or the glide's bands) and those of
      // what holds it.
      const regions = new Map<Element, Rect[]>()
      const visible = (element: Element | null): Rect[] => {
        if (!element) return [unbounded]
        const known = regions.get(element)
        if (known) return known
        let inside = visible(element.parentElement)
        const style = getComputedStyle(element)
        const box = element.getBoundingClientRect()
        const [clipsAcross, clipsDown] = [style.overflowX !== 'visible', style.overflowY !== 'visible']
        if (clipsAcross || clipsDown) {
          inside = meet(inside, [
            clipsAcross ? box.left : -Infinity,
            clipsDown ? box.top : -Infinity,
            clipsAcross ? box.right : Infinity,
            clipsDown ? box.bottom : Infinity,
          ])
        }
        const clip = style.clipPath
        if (clip.startsWith('polygon')) {
          const ys = [...clip.matchAll(/-?[\d.]+%\s+(-?[\d.]+)%/gu)].map(match => Number(match[1]))
          const bands: Rect[] = []
          for (let index = 0; index + 3 < ys.length; index += 4) {
            const [top = 0, bottom = 0] = [ys[index], ys[index + 2]]
            if (bottom > top) bands.push([-Infinity, box.top + (top / 100) * box.height, Infinity, box.top + (bottom / 100) * box.height])
          }
          inside = bands.flatMap(band => meet(inside, band))
        } else if (clip.startsWith('inset')) {
          const [top = 0, right = top, bottom = top, left = right] = (clip.match(/-?[\d.]+px/gu) ?? []).map(Number.parseFloat)
          inside = meet(inside, [box.left + left, box.top + top, box.right - right, box.bottom - bottom])
        }
        regions.set(element, inside)
        return inside
      }
      const runs: {text: string; node: number; box: Rect}[] = []
      const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT)
      let node = 0
      for (let text = walker.nextNode(); text; text = walker.nextNode(), node += 1) {
        const holder = text.parentElement
        // Text only assistive technology reads is clipped to a pixel: it draws nothing.
        if (!holder || !text.textContent?.trim() || holder.closest('.sr-only') || opacity(holder) <= least) continue
        const range = document.createRange()
        range.selectNodeContents(text)
        for (const rect of range.getClientRects()) {
          for (const part of meet(visible(holder), [rect.left, rect.top, rect.right, rect.bottom])) {
            runs.push({text: text.textContent.trim().slice(0, 32), node, box: part})
          }
        }
      }
      const sorted = runs.toSorted((a, b) => a.box[1] - b.box[1])
      const found: string[] = []
      for (const [index, run] of sorted.entries()) {
        for (const other of sorted.slice(index + 1)) {
          if (other.box[1] >= run.box[3]) break
          if (other.node === run.node) continue
          const across = Math.min(run.box[2], other.box[2]) - Math.max(run.box[0], other.box[0])
          const down = Math.min(run.box[3], other.box[3]) - Math.max(run.box[1], other.box[1])
          if (across > rounding && down > rounding) found.push(`"${run.text}" over "${other.text}"`)
        }
      }
      return found
    },
    {least: drawn, rounding: slack},
  )
}

/** Each frame of a switch to `filter` that draws text over text, with what it draws over what, from its first frame. */
async function switchFrames(page: Page, frame: Frame, filter: FilterPayload): Promise<string[]> {
  const failures: string[] = []
  await frame.evaluate(() => globalThis.frameClock?.manual(true))
  // Not awaited: the stage resolves once the renderer paints, which these steps drive.
  const sent = page.evaluate(payload => globalThis.projectionsStage.filter(payload), filter)
  // The glide is drawn and waits for its first frame.
  await expect
    .poll(() => frame.evaluate(() => document.getAnimations().length > 0 && (globalThis.frameClock?.waiting() ?? 0) > 0))
    .toBe(true)
  for (let index = 0; index < steps; index += 1) {
    await frame.evaluate(ms => globalThis.frameClock?.step(ms), frameMs)
    const over = await overlapping(frame)
    if (over.length) failures.push(`frame ${index + 1}: ${over.slice(0, 3).join(', ')}${over.length > 3 ? ', …' : ''}`)
  }
  await frame.evaluate(() => globalThis.frameClock?.manual(false))
  await sent
  return failures
}

for (const width of widths) {
  test(`api/phoenix-storefront at ${width} px: no text is drawn over text in any frame of a switch, either way`, async ({page}) => {
    test.slow()
    await page.setViewportSize({width, height: heights[width]})
    await controlFrames(page)
    const stage = await openStage(page, harnessInspector(), {
      scenario: 'api/phoenix-storefront',
      comparisonMode: 'diff',
      progress: 1,
      filter: changes,
      width,
      height: heights[width],
    })
    const handle = await stage.iframe.elementHandle()
    const frame = await handle.contentFrame()
    if (!frame) throw new Error('The renderer frame is missing')
    await stage.measure('settle')
    expect(await switchFrames(page, frame, everything), 'switching from Changes to All').toEqual([])
    await stage.measure('settle')
    expect(await switchFrames(page, frame, changes), 'switching from All to Changes').toEqual([])
  })
}
