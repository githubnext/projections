import {useLayoutEffect, useRef, type CSSProperties, type ReactNode, type RefObject} from 'react'
import type {Side} from '../modes.js'
import {ChipText, trimmed} from './chip-text.js'
import {drawnScale} from './whole-pixels.js'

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
 * stretched to the header's inner height. The side's word is `colour` at weight 600, centred by its capitals as the
 * revision is, and its box is a whole number of pixels wide so the rule after it lands on a whole pixel. A label that
 * only names the side (`Before` on the before pane) shows the side alone. Assistive technology reads the whole label
 * once, as `Before revision: <label>`, age included; what is drawn is hidden from it.
 */
export function PaneHeading({side, label, rule, colour}: {side: Side; label: ReactNode; rule: string; colour?: string}) {
  const word = useRef<HTMLSpanElement>(null)
  useWholeWidth(word)
  const text = typeof label === 'string' ? label.trim() : undefined
  const detailed = text !== sideWord(side)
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
        style={trimmed({fontWeight: 600, color: colour ?? 'var(--projections-color-fg, #1f2328)'})}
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
            <ChipText label={label} words={text !== undefined && genericLabels.has(text)} />
          </span>
        </>
      )}
    </>
  )
}
