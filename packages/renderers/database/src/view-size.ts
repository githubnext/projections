import {useLayoutEffect, useState, type RefObject} from 'react'
import {rendererLimits} from '@githubnext/projections-renderer-sdk/protocol'
import {unmeasuredWidth} from './constants.js'

/**
 * The width the schema is laid out for (the view's, with or without a scrollbar, so zoom never reflows it) and the
 * stage's inner size and vertical padding, measured before paint and on resize.
 */
export function useViewSize(view: RefObject<HTMLDivElement | null>) {
  const [available, setAvailable] = useState(unmeasuredWidth)
  const [stage, setStage] = useState<{width: number; height: number; padding: number}>()
  useLayoutEffect(() => {
    const element = view.current
    if (!element) return undefined
    const measure = () => {
      const style = getComputedStyle(element)
      const horizontal = Number.parseFloat(style.paddingLeft) + Number.parseFloat(style.paddingRight)
      const vertical = Number.parseFloat(style.paddingTop) + Number.parseFloat(style.paddingBottom)
      // Laid out for the view's width with or without a scrollbar (which only a zoomed schema has), so zoom never reflows it.
      const width = element.offsetWidth - horizontal
      if (width > 0) setAvailable(Math.floor(width))
      const inner = {width: element.clientWidth - horizontal, height: element.clientHeight - vertical, padding: vertical}
      setStage(previous =>
        previous?.width === inner.width && previous.height === inner.height && previous.padding === inner.padding ? previous : inner,
      )
    }
    measure()
    if (typeof ResizeObserver === 'undefined') return undefined
    const observer = new ResizeObserver(measure)
    observer.observe(element)
    return () => observer.disconnect()
  }, [view])
  return {available, stage}
}

/**
 * The frame height a content-sized host is asked for (`useFrameFill`), CSS px: the schema's own height (`natural`, at
 * its own size); zoomed in, the height it is drawn at (`scale`), up to the room the host allows (`cap`, its
 * stage-max-height, else the protocol's maximum), so the stage grows into the page before it pans. With the stage's
 * vertical padding.
 */
export function frameHeight(natural: number, scale: number, padding: number, cap: number | undefined): number {
  return Math.ceil(Math.max(natural, Math.min(natural * scale, (cap ?? rendererLimits.maxHeight) - padding)) + padding)
}

/** What sizes the stage in the commit it is drawn in (`useStageBox`). */
export interface StageBox {
  /** The stage, which a content-sized host's frame (`content`) is as tall as. */
  view: RefObject<HTMLDivElement | null>
  /** What the zoom box is centred in (`database-frame`). */
  frame: RefObject<HTMLDivElement | null>
  /** The box the drawing is scaled in. */
  zoom: RefObject<HTMLDivElement | null>
  /** The schema at its own size. */
  content: RefObject<HTMLDivElement | null>
  scale: number
  /** Whether the host sizes the frame to the content (`useFrameSizing`). */
  sized: boolean
  /** The stage's vertical padding, once measured. */
  padding: number | undefined
  cap: number | undefined
}

/**
 * Sizes the zoom box to the content's drawn height in every commit, before anything after it in the same commit
 * measures the stage, so the commit a new layout lands in centres and scrolls it at the size it settles at, and the
 * stage's kept view (`useKeptView`) places the view there. In a content-sized host it also centres the schema in the
 * frame height it asks for (`frameHeight`, clamped as the host clamps it), not in the frame's height now: the host's
 * resize reaches the frame some frames later, so the stage is at least that tall (it grows with the frame as it arrives)
 * and what the schema is centred in (`frame`) is as tall as the stage is inside at that height, as it is at rest. Followed later (the content's
 * measured height, `useNaturalHeight`, and the host's resize), the schema was re-centred after the view was placed: a
 * jump of the whole picture as a scope switch starts, and another as it settles.
 */
export function useStageBox({view, frame: centred, zoom, content, scale, sized, padding, cap}: StageBox): void {
  useLayoutEffect(() => {
    const [stage, around, box, drawn] = [view.current, centred.current, zoom.current, content.current]
    if (!stage || !around || !box || !drawn) return
    const height = drawn.offsetHeight * scale
    box.style.height = `${height}px`
    if (!sized || padding === undefined) {
      // A host that sizes the frame itself (or no longer sizes it to the content): the stage fills it again.
      stage.style.minHeight = ''
      around.style.height = ''
      around.style.flex = ''
      return
    }
    const frame = Math.min(
      rendererLimits.maxHeight,
      Math.max(rendererLimits.minHeight, frameHeight(drawn.offsetHeight, scale, padding, cap)),
    )
    const style = getComputedStyle(stage)
    const inside = frame - Number.parseFloat(style.paddingTop) - Number.parseFloat(style.paddingBottom)
    stage.style.minHeight = `${frame}px`
    around.style.height = `${inside}px`
    around.style.flex = 'none'
  })
}

/** The content's own height, measured before paint and on resize. */
export function useNaturalHeight(content: RefObject<HTMLDivElement | null>) {
  const [natural, setNatural] = useState<number>()
  useLayoutEffect(() => {
    const element = content.current
    if (!element) return undefined
    const measure = () => setNatural(element.offsetHeight)
    measure()
    const observer = new ResizeObserver(measure)
    observer.observe(element)
    return () => observer.disconnect()
  }, [content])
  return natural
}
