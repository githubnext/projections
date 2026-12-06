import type {CSSProperties, ReactNode} from 'react'
import {parseRevisionLabel} from '../revision-label.js'

const mono = 'var(--projections-font-family-mono, "Projector Mono", ui-monospace, SFMono-Regular, Menlo, monospace)'
const hash = /^[0-9a-f]{7,}$/u
/** The name's colour: the playback bar's text (its percent and step labels), muted. */
const chipNameColour = 'var(--ph-pane-chip-name, var(--ph-utility-muted, var(--projections-color-fg-muted, #59636e)))'
/**
 * The subject's: the same muted text, in the text face, so the name (an identifier, in mono) and the subject read
 * apart while both keep 4.5:1 on the chip's fill (a subtler colour fell below it).
 */
const chipSubjectColour = 'var(--ph-pane-chip-fg, var(--ph-utility-muted, var(--projections-color-fg-muted, #59636e)))'

/**
 * How much more readily a pane heading's subject gives up its width than its name: the subject is cut to nothing
 * before the name is cut at all (the name's share of the shrinking stays well under a layout unit until then).
 */
const subjectShrink = 1_000_000

/**
 * Text trimmed to its capitals and baseline (`text-box`), so the chip's box centres it by cap height: a capital E has
 * as much space above it as below. `shrink` lets it shrink by that factor and end in an ellipsis.
 */
export const trimmed = (style: CSSProperties, shrink = 0): CSSProperties => ({
  display: 'block',
  flex: `0 ${shrink} auto`,
  minWidth: 0,
  whiteSpace: 'nowrap',
  ...(shrink ? {overflowX: 'clip', overflowY: 'visible', textOverflow: 'ellipsis'} : {}),
  textBox: 'trim-both cap alphabetic',
  ...style,
})

/**
 * A pane chip's text, as the playback bar draws its text (`--ph-utility-muted`, regular weight): the revision's name
 * in the monospace face, then its commit subject, unquoted, in the text face and the same muted colour. Narrowed, the
 * subject is cut with an ellipsis first, then the name. The age is left to the chip's tooltip and to the heading's text
 * for assistive technology (`PaneHeading`), as is anything else a label says that the chip doesn't show. Labels that
 * name a side in words (`Before`) stay in the text face. With `tone: 'inherit'` (a header band, `PaneLabel`) the text
 * takes its header's colour instead of the chip's muted ones, so a host that recolours the header recolours it too.
 */
export function ChipText({label, words, tone = 'chip'}: {label: ReactNode; words: boolean; tone?: 'chip' | 'inherit'}): ReactNode {
  if (typeof label !== 'string') return label
  const nameColour = tone === 'chip' ? chipNameColour : 'inherit'
  const subjectColour = tone === 'chip' ? chipSubjectColour : 'inherit'
  if (words) return <span style={trimmed({color: nameColour}, 1)}>{label}</span>
  const {name, detail} = parseRevisionLabel(label)
  const subject = detail?.replace(/^"(.*)"$/u, '$1')
  return (
    <>
      <span
        style={trimmed(
          {
            fontFamily: mono,
            color: nameColour,
          },
          1,
        )}
      >
        {name}
      </span>
      {subject && (
        // A ref's commit (`HEAD~30 · 57b6e797`) is an identifier too.
        <span style={trimmed(hash.test(subject) ? {fontFamily: mono, color: subjectColour} : {color: subjectColour}, subjectShrink)}>
          {subject}
        </span>
      )}
    </>
  )
}
