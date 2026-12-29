import type {Page} from '@playwright/test'

declare global {
  /** Drives the renderer frame's animation frames by hand (see `controlFrames`). */
  var frameClock: {manual: (on: boolean) => void; step: (ms: number) => void} | undefined
}

/** One animation frame, ms. */
export const frameMs = 16

/** Steps read per scope switch once the new layout has arrived: more than the longest view change takes (`viewChangeLongestMs`). */
export const viewChangeSteps = 70

/**
 * Replaces the renderer frame's `requestAnimationFrame` with one stepped from the test while `frameClock.manual(true)`,
 * so a view change's frames (`useViewChange`) are read one at a time. Call before the page opens the stage.
 */
export async function controlFrames(page: Page): Promise<void> {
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
