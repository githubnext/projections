import {FRAME_HIDDEN_MS, FRAME_STALL_MS} from './constants.js'

/**
 * Hides a renderer's frame for a rendering of the page, then shows it again. Chrome sends a sandboxed frame's document
 * its new size only once the document's compositor has drawn at the size before, and that compositor can stop drawing
 * for good: raster work scheduled while the raster for the size before still runs may never run, so the frame never
 * commits again. The frame's element is then laid out at its new size while its document keeps the old one. A hidden
 * frame drops the raster its compositor waits for, and once shown again it is sent its size. `visibility`, unlike
 * `display`, hides it without laying it out again, so neither the renderer nor the host hears of a resize.
 */
async function reshow(iframe: HTMLIFrameElement): Promise<void> {
  const {visibility} = iframe.style
  iframe.style.visibility = 'hidden'
  // The page renders the hidden frame (two animation frames: the second starts after the first's rendering), and the
  // browser hides the frame's document, before it is shown again.
  await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)))
  await new Promise(resolve => setTimeout(resolve, FRAME_HIDDEN_MS))
  iframe.style.visibility = visibility
}

/**
 * Watches a renderer's frame for a stalled resize: called with its document's height (`innerHeight`) while a stage waits
 * for the frame to arrive at its height, it shows the frame again (`reshow`) once its element has been laid out at
 * another height for `FRAME_STALL_MS`, and again each time that lasts as long since. A frame whose element isn't laid
 * out at its new height yet (its host hasn't applied it) is only late, and is left alone.
 */
export function stallWatch(iframe: HTMLIFrameElement): (inner: number) => Promise<void> {
  let since: number | undefined
  return async inner => {
    if (Math.abs(iframe.clientHeight - inner) <= 1) {
      since = undefined
      return
    }
    since ??= performance.now()
    if (performance.now() - since <= FRAME_STALL_MS) return
    await reshow(iframe)
    since = undefined
  }
}
