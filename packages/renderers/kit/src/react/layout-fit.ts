// Layout the kit reads back from the page before paint, and marks for its stylesheet: a token longer than its line
// (`useTokenFit`), a replacement whose new value wraps under its old one (`useReplacementFit`). Each kind registers its
// elements, is measured once for all of them after a commit (a microtask, before paint), and again when the box their
// lines are laid out in changes width or a font arrives.
import {useLayoutEffect, useRef, type RefObject} from 'react'
import {layoutFitWidthSlack as widthSlack} from '../constants/react.js'

/** The box an element's lines are laid out in: its nearest ancestor that isn't an inline box. */
export function lineBox(element: HTMLElement): HTMLElement | undefined {
  for (let node = element.parentElement; node; node = node.parentElement) {
    const display = getComputedStyle(node).display
    if (display !== 'inline' && display !== 'contents') return node
  }
  return undefined
}

/** A box's content width now, as a `ResizeObserver` reports it (`contentRect.width`): inside its borders and padding. */
function contentWidth(box: Element): number {
  const style = getComputedStyle(box)
  const sides = ['borderLeftWidth', 'borderRightWidth', 'paddingLeft', 'paddingRight'] as const
  return box.getBoundingClientRect().width - sides.reduce((sum, side) => sum + (Number.parseFloat(style[side]) || 0), 0)
}

/** Each kind of layout fit waiting for its microtask to measure what a commit drew (`settleLayoutFits`). */
const pending = new Set<() => void>()

/**
 * Measures and marks now what each kind of layout fit would after this commit, in a microtask: so what reads the page as
 * it is about to be painted (the page glide, measuring where each block goes) reads it fitted, as painted.
 */
export function settleLayoutFits(): void {
  // Each run takes itself out of the set: iterate a copy.
  const runs = Array.from(pending)
  for (const run of runs) run()
}

/**
 * A kind of layout fit: `measure` reads and marks every registered element that is still on the page, all at once, so
 * the page lays out twice however many there are. Returns the hook that registers an element (its ref) while `active`.
 */
export function layoutFit(measure: (elements: HTMLElement[]) => void): (active: boolean) => RefObject<HTMLSpanElement | null> {
  const registered = new Set<HTMLElement>()
  // The boxes their lines are laid out in, each watched for a change of width, and the width last reported for it.
  const watched = new Map<Element, number | undefined>()
  let observer: ResizeObserver | undefined
  let scheduled = false
  let fontsWatched = false

  /** Watches each line box for a change of width, and stops watching the ones no element is in any more. */
  function watch(boxes: ReadonlySet<Element>): void {
    if (typeof ResizeObserver === 'undefined') return
    observer ??= new ResizeObserver(entries => {
      // A box's width is compared with the width it had when its elements were measured: a box that settles after
      // that (a list of fields measuring its own columns) is measured again.
      const resized = entries.filter(entry => {
        const before = watched.get(entry.target)
        watched.set(entry.target, entry.contentRect.width)
        return before !== undefined && Math.abs(before - entry.contentRect.width) > widthSlack
      })
      if (resized.length > 0) run()
    })
    for (const box of watched.keys()) {
      if (boxes.has(box)) continue
      observer.unobserve(box)
      watched.delete(box)
    }
    for (const box of boxes) {
      if (watched.has(box)) continue
      watched.set(box, contentWidth(box))
      observer.observe(box)
    }
  }

  /** Reads and marks every registered element still on the page, then watches the boxes their lines are in. */
  function run(): void {
    scheduled = false
    pending.delete(run)
    const elements = [...registered].filter(element => element.isConnected)
    measure(elements)
    watch(new Set(elements.map(lineBox).filter(box => box !== undefined)))
  }

  /** Measures once every element drawn in this commit has registered, before the page is painted (a microtask). */
  const schedule = (): void => {
    if (scheduled) return
    scheduled = true
    pending.add(run)
    // Unless something settled it first (`settleLayoutFits`).
    queueMicrotask(() => {
      if (scheduled) run()
    })
  }

  /** Measures again when a font arrives: an element's width is its font's. */
  const watchFonts = (document: Document): void => {
    if (fontsWatched || !('fonts' in document)) return
    fontsWatched = true
    document.fonts.addEventListener('loadingdone', schedule)
  }

  return function useLayoutFit(active: boolean): RefObject<HTMLSpanElement | null> {
    const ref = useRef<HTMLSpanElement>(null)
    useLayoutEffect(() => {
      const element = ref.current
      if (!active || !element) return undefined
      registered.add(element)
      watchFonts(element.ownerDocument)
      return () => {
        registered.delete(element)
      }
    }, [active])
    // Every drawing may change an element or its line: measured again, once for all of them.
    useLayoutEffect(() => {
      if (active && ref.current) schedule()
    })
    return ref
  }
}
