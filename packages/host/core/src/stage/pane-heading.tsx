import {useLayoutEffect, useRef, type CSSProperties, type ReactNode, type RefObject} from 'react'
import type {Side} from '../modes.js'
import {ChipText, trimmed} from './chip-text.js'
import {drawnScale} from './whole-pixels.js'
import type {RevisionFacts} from '../revision-label.js'

/** Text only assistive technology reads. */
export const srOnly: CSSProperties = {
  position: 'absolute',
  width: 1,
  height: 1,
  margin: -1,
  padding: 0,
  overflow: 'hidden',
  clipPath: 'inset(50%)',
  whiteSpace: 'nowrap',
  border: 0,
}

/** Labels that name a side in words rather than a revision: they stay in the text face. */
export const genericLabels = new Set(['Before', 'After', 'A', 'B'])

const sideWord = (side: Side) => (side === 'before' ? 'Before' : 'After')

/**
 * A pane's revision label without the side it already names: a pair picker tells a saved comparison's two sides apart as
 * `Before · 2749e6e7` and `After · d0c4770e`, and a heading says the side itself, so that pane shows `2749e6e7`. A label
 * that names the other side (the pair swapped) keeps it.
 */
export function paneRevisionLabel(side: Side, label: ReactNode): ReactNode {
  const prefix = `${sideWord(side)} · `
  return typeof label === 'string' && label.startsWith(prefix) && label.length > prefix.length ? label.slice(prefix.length) : label
}

/**
 * Gives a box whose width its text decides a whole number of pixels (its `min-width`, so text that grows still widens
 * it), so whatever follows it in a row starts on a whole pixel, measured again when fonts finish loading (a narrower face
 * would leave it at the wider one's width). Left as laid out under a transform that scales it, where a CSS pixel isn't
 * a screen pixel.
 */
function useWholeWidth(ref: RefObject<HTMLElement | null>): void {
  useLayoutEffect(() => {
    const element = ref.current
    if (!element) return undefined
    const round = () => {
      element.style.minWidth = ''
      if (Math.abs(drawnScale(element) - 1) > 1e-6) return
      const {width} = element.getBoundingClientRect()
      if (Math.abs(Math.ceil(width) - width) > 0.01) element.style.minWidth = `${Math.ceil(width)}px`
    }
    round()
    const observer = new ResizeObserver(round)
    observer.observe(element)
    const fonts = element.ownerDocument.fonts as FontFaceSet | undefined
    fonts?.addEventListener('loadingdone', round)
    void fonts?.ready.then(round)
    return () => {
      observer.disconnect()
      fonts?.removeEventListener('loadingdone', round)
    }
  }, [ref])
}

/**
 * A pane's heading, the one every pane header draws (side by side and swipe's chips and bands, and `PaneLabel`): which
 * side it is, in words (`Before`, `After`), then a rule, then the revision (`ChipText`: its name in mono, then its commit
 * subject). Its parts are flex items of the header, which sets the gap between them as its own inline padding, so the
 * edge, the side, the rule and the revision sit evenly apart; a header at its pane's right edge lays them out in
 * reverse (`flex-direction: row-reverse`), so the side is at the outer edge either way and is read first. Narrowed, the
 * subject is cut first, then the name; the side never is.
 *
 * The rule is `rule` (a header's own `border` shorthand, so it is drawn as the header's edge is) on the rule's start,
 * stretched to the header's inner height. The side's word is at weight 600 (in the text colour in a chip, else the
 * header's own, `tone`), centred by its capitals as the revision is, and its box is a whole number of pixels wide so the rule after it lands on a whole pixel. A label that
 * only names the side (`Before` on the before pane) shows the side alone. Assistive technology reads the whole label
 * once, as `Before revision: <label>`, age included; what is drawn is hidden from it. A label that starts with its own
 * side (`Before · 2749e6e7`) has it left out (`paneRevisionLabel`). Given the revision's facts (`revision`), it draws
 * their parts rather than reading the label back, and still says the label.
 */
export function PaneHeading({
  side,
  label: given,
  revision,
  rule,
  tone = 'inherit',
}: {
  side: Side
  label: ReactNode
  /** The revision's parts as data: drawn as they are (`ChipText`), never read back from `label`, which is still what is said. */
  revision?: RevisionFacts | undefined
  rule: string
  /** `chip`: the side in the text colour and the revision in the chip's muted ones; `inherit`: all in the header's colour. */
  tone?: 'chip' | 'inherit'
}) {
  const word = useRef<HTMLSpanElement>(null)
  useWholeWidth(word)
  const label = paneRevisionLabel(side, given)
  const text = typeof label === 'string' ? label.trim() : undefined
  const detailed = revision !== undefined || text !== sideWord(side)
  return (
    <>
      {/* What assistive technology reads, the whole label once: what's drawn is hidden from it. */}
      <span style={srOnly}>
        {sideWord(side)} revision{detailed && ': '}
        {detailed && label}
      </span>
      <span
        ref={word}
        aria-hidden="true"
        data-pane-side=""
        style={trimmed({fontWeight: 600, color: tone === 'chip' ? 'var(--projections-color-fg, #1f2328)' : 'inherit'})}
      >
        {sideWord(side)}
      </span>
      {detailed && (
        <>
          <span aria-hidden="true" data-pane-rule="" style={{flex: 'none', alignSelf: 'stretch', width: 0, borderInlineStart: rule}} />
          {/* Its own row, so a reversed header still reads name, then subject, with the header's gap between them. */}
          <span
            aria-hidden="true"
            data-pane-revision=""
            style={{display: 'flex', alignItems: 'center', gap: 'inherit', flex: '0 1 auto', minWidth: 0}}
          >
            <ChipText label={label} revision={revision} words={text !== undefined && genericLabels.has(text)} tone={tone} />
          </span>
        </>
      )}
    </>
  )
}
