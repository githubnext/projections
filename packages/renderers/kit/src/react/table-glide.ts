// Keep a table's horizontal scroll box around its rows while they glide to a new scope.
import {viewChangeAnimationId} from '@githubnext/projections-renderer-sdk/presentation'
import {glideFrames, type GlideItem} from '../scope-glide.js'

/**
 * A DataTable's horizontal scroll box also clips vertically. Keep its bottom with the rows gliding to their new places,
 * shrinking or growing, even if a switch reverses partway. Hold the frame's final layout height while it moves, so
 * later content keeps its own glide.
 */
export function tableClipAnimations(
  items: readonly GlideItem<Element>[],
  duration: number,
  drawnScale: (element: Element) => {y: number},
): Animation[] {
  const animations: Animation[] = []
  for (const item of items) {
    if (!(item.key instanceof HTMLElement) || !item.key.classList.contains('pk-table-scroll') || !item.was) continue
    const frame = item.key.parentElement
    if (!frame?.classList.contains('pk-table-frame')) continue
    const scale = drawnScale(item.key).y
    const extra = (item.was.height - item.now.height) / scale
    if (!extra) continue
    const height = Number.parseFloat(getComputedStyle(item.key).height)
    const frameHeight = getComputedStyle(frame).height
    const frames = glideFrames({key: item.key, offset: {x: 0, y: extra}, arrives: false, opens: false}, duration)
    animations.push(frame.animate([{height: frameHeight}, {height: frameHeight}], {duration, id: viewChangeAnimationId}))
    animations.push(
      item.key.animate(
        frames.map(({offset, y}) => ({offset, height: `${height + y}px`})),
        {duration, id: viewChangeAnimationId},
      ),
    )
  }
  return animations
}
