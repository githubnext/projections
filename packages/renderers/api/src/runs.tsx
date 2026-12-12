import {Fragment, type ReactNode} from 'react'
import {keyed} from '@githubnext/projections-renderer-sdk/presentation'
import {BreakableText} from '@githubnext/projections-renderer-kit/react'
import {parameterBreaks, partsAt} from './parts.js'
import type {Segment, Token} from './signature.js'

/** The text of the run after `index`, or nothing after the last (see `BreakableText`'s `next`). */
const nextText = (runs: readonly {text: string}[], index: number) => runs.at(index + 1)?.text ?? ''

/** Each kind of changed run of a signature's inline diff, as its element: struck where removed, marked where added. */
const segmentTags = {removed: 'del', added: 'ins'} as const

/**
 * A changed run cut into the white space it starts and ends with and the text between, which its mark covers. White
 * space carries nothing that changed, and marked, it runs the mark up against the unchanged token beside it (an added
 * `"trunk-3c12p" | ` against the `"trunk-4c1p"` after it), so it is drawn unmarked. A run of white space alone keeps its
 * mark, or its change wouldn't show.
 */
function markedSpan(text: string): {before: string; marked: string; after: string} {
  const marked = text.trim()
  if (!marked) return {before: '', marked: text, after: ''}
  const start = text.indexOf(marked)
  return {before: text.slice(0, start), marked, after: text.slice(start + marked.length)}
}

/** A changed run, its text in its mark and the white space at its edges outside it (`markedSpan`), breaking as one run. */
function Changed({text, next, mark}: {text: string; next: string; mark: (children: ReactNode) => ReactNode}) {
  const {before, marked, after} = markedSpan(text)
  return (
    <>
      {before && (
        <span>
          <BreakableText text={before} next={`${marked}${after}${next}`} />
        </span>
      )}
      {mark(<BreakableText text={marked} next={`${after}${next}`} />)}
      {after && (
        <span>
          <BreakableText text={after} next={next} />
        </span>
      )}
    </>
  )
}

export const segmentElement = (segment: Segment, index: number, segments: readonly Segment[]) => {
  const next = nextText(segments, index)
  if (segment.kind === 'same') {
    return (
      <span key={index}>
        <BreakableText text={segment.text} next={next} />
      </span>
    )
  }
  const Tag = segmentTags[segment.kind]
  return <Changed key={index} text={segment.text} next={next} mark={children => <Tag data-change-hue={segment.kind}>{children}</Tag>} />
}

/**
 * Runs that wrap first between parameters (`parameterBreaks`): each part between break points is one unit, which moves
 * to the next line whole, and wraps inside only when it alone is too long, where the kit's `BreakableText` breaks it.
 * Between two parts is the space or line break they were cut at, so the next overload still starts its own line. Runs
 * with no break point are drawn as they are.
 */
function Parts<T extends {text: string}>({runs, draw}: {runs: readonly T[]; draw: (runs: readonly T[]) => ReactNode}) {
  const text = runs.map(run => run.text).join('')
  const breaks = parameterBreaks(text)
  if (!breaks.length) return draw(runs)
  const separators = breaks.map(at => text.charAt(at))
  return keyed(partsAt(runs, breaks), part => part.map(run => run.text).join('')).map(([key, part], index) => (
    <Fragment key={key}>
      {index > 0 && separators[index - 1]}
      <span className="api-part">{draw(part)}</span>
    </Fragment>
  ))
}

/** A plain signature, wrapping between its parameters. */
export function Plain({text}: {text: string}) {
  return <Parts runs={[{text}]} draw={runs => <BreakableText text={runs.map(run => run.text).join('')} />} />
}

/** A revision's runs, marking the ones the other revision lacks. */
export function Marked({tokens}: {tokens: Token[]}) {
  return (
    <Parts
      runs={tokens}
      draw={part =>
        // Each run knows the one after it, so a line breaks between runs only where the whole part may (`BreakableText`).
        keyed(part, token => `${token.changed ? 'changed' : 'same'}:${token.text}`).map(([key, token], index) => {
          const next = nextText(part, index)
          if (token.changed) return <Changed key={key} text={token.text} next={next} mark={children => <mark>{children}</mark>} />
          return (
            <span key={key}>
              <BreakableText text={token.text} next={next} />
            </span>
          )
        })
      }
    />
  )
}

/** Merged runs, wrapping between parameters. */
export function Segments({segments}: {segments: readonly Segment[]}) {
  return <Parts runs={segments} draw={part => part.map(segmentElement)} />
}
