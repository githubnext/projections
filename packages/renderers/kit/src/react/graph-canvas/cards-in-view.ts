// The cards the person can see: what a new scope keeps in place (see `useViewChange`).
import {useCallback, useEffect, type Dispatch, type RefObject, type SetStateAction} from 'react'
import {cardsInViewSettleMs, pixelTolerance} from '../../constants.js'

/** No cards in view: before the view is first read. */
export const noCardsInView: readonly string[] = []

/** A drawn card's ID: an entity's, or a synthetic card's (a fold's). */
function cardId(element: Element): string | null {
  return element.getAttribute('data-entity-id') ?? element.getAttribute('data-graph-synthetic')
}

/**
 * The cards in `scroller`'s view, best first: changed cards (`data-change`) before unchanged ones, then those wholly in
 * view, then the nearest the view's centre: every one, as which a new scope also draws isn't known here. Boundaries are
 * left out: they hold cards, rather than being one to keep in place.
 */
export function cardsInView(scroller: HTMLElement): string[] {
  const view = scroller.getBoundingClientRect()
  const centre = {x: view.left + view.width / 2, y: view.top + view.height / 2}
  const seen = [...scroller.querySelectorAll('svg.graph .graph-node:not(.graph-group)')].flatMap(element => {
    const id = cardId(element)
    const box = element.getBoundingClientRect()
    const width = Math.min(box.right, view.right) - Math.max(box.left, view.left),
      height = Math.min(box.bottom, view.bottom) - Math.max(box.top, view.top)
    if (id === null || width <= 0 || height <= 0) return []
    const whole = width >= box.width - pixelTolerance && height >= box.height - pixelTolerance
    const distance = Math.hypot(box.left + box.width / 2 - centre.x, box.top + box.height / 2 - centre.y)
    return [{id, changed: element.hasAttribute('data-change'), whole, distance}]
  })
  return seen
    .toSorted((a, b) => Number(b.changed) - Number(a.changed) || Number(b.whole) - Number(a.whole) || a.distance - b.distance)
    .map(card => card.id)
}

/**
 * Reads the cards in view (`cardsInView`) into `setIds`: as soon as the scope asked for (`scope`) changes, while the
 * old layout is still drawn, before the new one can arrive; on the next animation frame after a new layout (`layout`)
 * is drawn or a view change stops moving the cards (`moving`); and once the view rests after the person scrolls, it
 * resizes or the frame drawn (`frame`) changes, as it does while an animated comparison plays or is scrubbed. Never
 * while a view change moves the cards. The same cards keep the same value, so the drawing doesn't render again as the
 * person scrolls.
 */
export function useCardsInView(
  scrollerRef: RefObject<HTMLElement | null>,
  scope: unknown,
  layout: unknown,
  frame: unknown,
  moving: boolean,
  setIds: Dispatch<SetStateAction<readonly string[]>>,
): void {
  // Reads the view's cards into `setIds`, or does nothing without a view.
  const read = useCallback(() => {
    const element = scrollerRef.current
    if (!element) return
    const next = cardsInView(element)
    setIds(current => (current.length === next.length && current.every((id, index) => id === next[index]) ? current : next))
  }, [scrollerRef, setIds])
  useEffect(() => {
    if (moving) return undefined
    // Right after this commit, not a frame later: the layout the new scope asked for is on its way.
    let live = true
    queueMicrotask(() => {
      if (live) read()
    })
    return () => {
      live = false
    }
  }, [scope, moving, read])
  useEffect(() => {
    const view = scrollerRef.current?.ownerDocument.defaultView
    if (!view || moving) return undefined
    const request = view.requestAnimationFrame(read)
    return () => view.cancelAnimationFrame(request)
  }, [scrollerRef, layout, moving, read])
  useEffect(() => {
    const element = scrollerRef.current
    if (!element || moving) return undefined
    let timer: ReturnType<typeof setTimeout> | undefined
    const settle = () => {
      clearTimeout(timer)
      timer = setTimeout(read, cardsInViewSettleMs)
    }
    settle()
    element.addEventListener('scroll', settle, {passive: true})
    const observer = new ResizeObserver(settle)
    observer.observe(element)
    return () => {
      clearTimeout(timer)
      element.removeEventListener('scroll', settle)
      observer.disconnect()
    }
  }, [scrollerRef, frame, moving, read])
}
