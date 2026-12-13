// Text cut to a number of lines: whole up to its limit, then ending in an ellipsis, its whole text its tooltip.
import {useLayoutEffect, useRef, useState, type ReactNode} from 'react'

/** How many lines an element's words are drawn on. */
function lineCount(element: Element): number {
  const range = document.createRange()
  range.selectNodeContents(element)
  return new Set([...range.getClientRects()].filter(rect => rect.width > 0).map(rect => Math.round(rect.top))).size
}

/** The nearest box around an element that lays out lines (not inline, nor `display: contents`). */
function lineBox(element: Element): Element | undefined {
  for (let node = element.parentElement; node; node = node.parentElement) {
    const display = getComputedStyle(node).display
    if (display !== 'inline' && display !== 'contents') return node
  }
  return undefined
}

/** Props of `LineLimitedText`. */
export interface LineLimitedTextProps {
  /** The words, whole in the tooltip once they are cut. */
  text: string
  /** The most lines they wrap onto before they end in an ellipsis; `null` for no limit. At least 1. */
  lines: number | null
  /** Classes for the text, whole or cut. */
  className?: string
  /**
   * Whether the words are a label while whole (the kit's `pk-label`, centred on their capitals with whole line
   * heights); cut, their lines are whole pixels tall instead (`pk-line-limit`), as tall as the label's.
   */
  label?: boolean
  /**
   * What draws the words, when not `text` as it is: data text that breaks only where the kit's line-break rule breaks
   * it (`BreakableText`), say. It draws `text`, which stays the tooltip and what is measured.
   */
  children?: ReactNode
}

/**
 * Words whole however many lines they take up to `lines` (a label with `label`, centred on its capitals); past them, cut to that many lines ending in an ellipsis (`pk-line-limit`, text.css), its whole text its tooltip.
 * The words stay whole in the document either way, so its accessible name is always all of them. With `null`, always
 * whole. Measured as it lays out and again whenever its box resizes, so it is cut only while it doesn't fit.
 */
export function LineLimitedText({text, lines, className, label = false, children}: LineLimitedTextProps) {
  const element = useRef<HTMLSpanElement>(null)
  const [cut, setCut] = useState(false)
  const most = lines === null ? null : Math.max(1, Math.floor(lines))
  useLayoutEffect(() => {
    const box = element.current
    if (!box || most === null) {
      setCut(false)
      return undefined
    }
    // Cut, it stays cut while lines are hidden; whole, it is cut once it runs past `most` lines.
    const measure = () => setCut(box.classList.contains('pk-line-limit') ? box.scrollHeight > box.clientHeight + 1 : lineCount(box) > most)
    measure()
    const observer = new ResizeObserver(measure)
    observer.observe(box)
    // An inline box's resizes aren't reported: the box it lays out in is watched too, so a narrower one cuts it.
    const holder = lineBox(box)
    if (holder) observer.observe(holder)
    return () => observer.disconnect()
  }, [text, most])
  const limit: Record<string, string> = cut && most !== null ? {'--pk-line-limit': String(most)} : {}
  const classes = [className, cut ? 'pk-line-limit' : label && 'pk-label'].filter(Boolean).join(' ')
  return (
    <span ref={element} className={classes || undefined} style={limit} {...(cut ? {title: text} : {})}>
      {children ?? text}
    </span>
  )
}
