import type {CSSProperties, ReactNode} from 'react'
import {readRevisionLabel, revisionChipDetail, revisionName, type RevisionFacts} from '../revision-label.js'
import {subjectShrink} from '../constants.js'
import {useHostMessages} from '../ui/messages.js'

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
 *
 * Given the revision's facts (`revision`), it draws their parts, worded in the host's messages (the working tree's
 * name, that it has uncommitted changes), and never reads `label` back; without them, it reads a string label's parts
 * back (`readRevisionLabel`), for hosts that send only the text.
 */
export function ChipText({
  label,
  revision,
  words,
  tone = 'chip',
}: {
  label: ReactNode
  revision?: RevisionFacts | undefined
  words: boolean
  tone?: 'chip' | 'inherit'
}): ReactNode {
  const messages = useHostMessages()
  const nameColour = tone === 'chip' ? chipNameColour : 'inherit'
  const subjectColour = tone === 'chip' ? chipSubjectColour : 'inherit'
  if (revision) {
    const detail = revisionChipDetail(revision, messages)
    return <RevisionParts name={revisionName(revision, messages)} detail={detail} nameColour={nameColour} subjectColour={subjectColour} />
  } else if (typeof label !== 'string') return label
  else if (words) return <span style={trimmed({color: nameColour}, 1)}>{label}</span>
  const {name, detail} = readRevisionLabel(label)
  const subject = detail?.replace(/^"(.*)"$/u, '$1')
  return (
    <RevisionParts
      name={name}
      // A ref's commit (`HEAD~30 · 57b6e797`) is an identifier too.
      detail={subject ? {text: subject, commit: hash.test(subject)} : undefined}
      nameColour={nameColour}
      subjectColour={subjectColour}
    />
  )
}

/** A revision's name in the monospace face, then its subject (or its commit, also in mono) in the subject's colour. */
function RevisionParts({
  name,
  detail,
  nameColour,
  subjectColour,
}: {
  name: string
  detail: {text: string; commit: boolean} | undefined
  nameColour: string
  subjectColour: string
}): ReactNode {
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
      {detail && (
        <span style={trimmed(detail.commit ? {fontFamily: mono, color: subjectColour} : {color: subjectColour}, subjectShrink)}>
          {detail.text}
        </span>
      )}
    </>
  )
}
