// The token rule in HTML (`BreakableText`'s `pk-token`): a token of several segments is an inline block, so a line
// breaks between tokens where one fits, and the token moves to the next line whole, while the text's narrowest width
// (a table column's, a flex item's) is still its longest segment's. A token longer than a line wraps inside that block,
// which then fills its line and holds its lines apart from the text's: so it is marked (`data-pk-long`) and drawn
// inline instead, breaking at its own break opportunities with the text around it. What follows it shares its last
// line, and its further lines start where any further line of its text does (a signature's hanging indent).
import {useLayoutEffect, useRef, type RefObject} from 'react'

/** Where a token longer than its line is marked, so the stylesheet lets it break inside. */
export const longTokenAttribute = 'data-pk-long'

/** The breakable texts holding tokens, measured together. */
const registered = new Set<HTMLElement>()
/** The boxes their lines are laid out in, each watched for a change of width, and the width last reported for it. */
const watched = new Map<Element, number | undefined>()
let observer: ResizeObserver | undefined
let scheduled = false

/** The box a breakable text's lines are laid out in: its nearest ancestor that isn't an inline box. */
function lineBox(element: HTMLElement): HTMLElement | undefined {
  for (let node = element.parentElement; node; node = node.parentElement) {
    const display = getComputedStyle(node).display
    if (display !== 'inline' && display !== 'contents') return node
  }
  return undefined
}

/**
 * Whether a token drawn as a block of its own wraps inside it: some of its text is drawn below the middle of its first
 * line (a run in another font on the same line sits a little higher or lower, never that far).
 */
function wraps(token: HTMLElement): boolean {
  const range = token.ownerDocument.createRange()
  range.selectNodeContents(token)
  const drawn = [...range.getClientRects()].filter(box => box.width > 0)
  const [first] = drawn
  return first !== undefined && drawn.some(box => box.top > first.top + first.height / 2)
}

/**
 * Marks every registered token longer than its line and unmarks the rest. Each is read as a block of its own, all at
 * once, and then marked, so the page lays out twice however many there are: whether a token wraps never depends on
 * another's being marked, since one that fits its line is moved to a line of its own where it doesn't follow the text
 * before it.
 */
function measure(): void {
  scheduled = false
  const texts = [...registered].filter(text => text.isConnected)
  const tokens = texts.flatMap(text => [...text.querySelectorAll<HTMLElement>(':scope > .pk-token')])
  for (const token of tokens) token.removeAttribute(longTokenAttribute)
  const long = tokens.filter(wraps)
  for (const token of long) token.setAttribute(longTokenAttribute, '')
  watch(new Set(texts.map(lineBox).filter(box => box !== undefined)))
}

/** Watches each line box for a change of width, and stops watching the ones no token is in any more. */
function watch(boxes: ReadonlySet<Element>): void {
  if (typeof ResizeObserver === 'undefined') return
  observer ??= new ResizeObserver(entries => {
    // A box's first report, as it starts being watched, is the width it was just measured at.
    const resized = entries.filter(entry => {
      const before = watched.get(entry.target)
      watched.set(entry.target, entry.contentRect.width)
      return before !== undefined && before !== entry.contentRect.width
    })
    if (resized.length > 0) measure()
  })
  for (const box of watched.keys()) {
    if (boxes.has(box)) continue
    observer.unobserve(box)
    watched.delete(box)
  }
  for (const box of boxes) {
    if (watched.has(box)) continue
    watched.set(box, undefined)
    observer.observe(box)
  }
}

/** Measures once every text drawn in this commit has registered, before the page is painted (a microtask). */
function schedule(): void {
  if (scheduled) return
  scheduled = true
  queueMicrotask(measure)
}

let fontsWatched = false
/** Measures again when a font arrives: a token's width is its font's. */
function watchFonts(document: Document): void {
  if (fontsWatched || !('fonts' in document)) return
  fontsWatched = true
  document.fonts.addEventListener('loadingdone', schedule)
}

/**
 * A ref for a breakable text's element when it holds tokens (`active`): its tokens longer than their line are marked
 * (`longTokenAttribute`) before paint whenever it is drawn, and again when the box its lines are in changes width or a
 * font arrives. Until measured (a page drawn without layout) every token is a block of its own.
 */
export function useTokenFit(active: boolean): RefObject<HTMLSpanElement | null> {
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
  // Every drawing may change a token or its line: measured again, once for all of them.
  useLayoutEffect(() => {
    if (active && ref.current) schedule()
  })
  return ref
}
