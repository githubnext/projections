// A changed passage of prose drawn where it changed, as one paragraph (`PassageDiff`): the SDK's sentence-level
// `passageDiff`, its light edits drawn word by word, each edit compared on its own (`proseDiffPieces`), and its rewrites
// as the old sentences, then the new ones.
import {Fragment, useMemo} from 'react'
import {
  changedValue,
  contextAttribute,
  keyed,
  passageDiff,
  type PassageDiffOptions,
  type PassageDiffResult,
  type SentenceSplitter,
} from '@githubnext/projections-renderer-sdk/presentation'
import {Prose} from './components.js'
import {useSentenceSplitter} from './sentence-splitter.js'
import {proseDiffPieces, type ProseDiffResult, type ProsePiece} from '../diff/prose-diff.js'
import {DrawnProseDiff} from './prose-diff.js'
import {useHeldPane} from './shell/frame.js'
import {ValueMark} from './value-mark.js'
import {ChangedValueScope} from './changed-text.js'

/** Where unchanged sentences not drawn are: before the first change, between two, or after the last. */
type Where = 'earlier' | 'between' | 'later'

/**
 * One stretch of a drawn passage diff, in reading order: a count of unchanged sentences, a passage read word by word
 * (its pieces, each unchanged or a light edit, `proseDiffPieces`), or a rewrite. All of them run in one paragraph.
 */
type Segment =
  | {kind: 'count'; count: number; where: Where}
  | {kind: 'words'; pieces: ProsePiece[]; diff: ProseDiffResult}
  | {kind: 'rewrite'; before: string; after: string}

/** Pieces with the spaces at their two ends trimmed, as the passage they make is drawn. */
function trimmed(pieces: ProsePiece[]): ProsePiece[] {
  const last = pieces.length - 1
  return pieces.map((piece, index) => {
    const trim = (text: string) => {
      const start = index === 0 ? text.trimStart() : text
      return index === last ? start.trimEnd() : start
    }
    return {...piece, before: trim(piece.before), after: trim(piece.after)}
  })
}

/** A stretch's two wordings, whole. */
const wording = (pieces: readonly ProsePiece[], side: 'before' | 'after') => pieces.map(piece => piece[side]).join('')

/** A count of unchanged sentences not drawn, as a marker in the paragraph: "… 1 sentence unchanged …". */
const unchanged = (count: number) => `… ${String(count)} ${count === 1 ? 'sentence' : 'sentences'} unchanged …`

/**
 * A passage diff as the stretches it draws, in reading order: each hunk's unchanged sentences and light edits read
 * word by word as one passage, kept as its pieces so only the edits are compared, each rewrite on its own, and the
 * unchanged sentences around the hunks counted.
 */
function segments(diff: PassageDiffResult): Segment[] {
  const drawn: Segment[] = []
  diff.hunks.forEach((hunk, index) => {
    if (hunk.earlier > 0) drawn.push({kind: 'count', count: hunk.earlier, where: index === 0 ? 'earlier' : 'between'})
    let pieces: ProsePiece[] = []
    const flush = () => {
      if (pieces.some(piece => piece.before.trim() || piece.after.trim())) {
        const words = trimmed(pieces)
        drawn.push({kind: 'words', pieces: words, diff: proseDiffPieces(words)})
      }
      pieces = []
    }
    for (const part of hunk.parts) {
      if (part.op !== 'same' && part.rewrite) {
        flush()
        drawn.push({kind: 'rewrite', before: part.before.trim(), after: part.after.trim()})
      } else {
        pieces.push({before: part.before, after: part.after, changed: part.op !== 'same'})
      }
    }
    flush()
  })
  if (diff.later > 0) drawn.push({kind: 'count', count: diff.later, where: 'later'})
  return drawn
}

/** A stretch's key: what it draws, so it stays with its words as others come and go. */
function segmentKey(segment: Segment): string {
  if (segment.kind === 'count') return `count:${segment.where}:${String(segment.count)}`
  if (segment.kind === 'words') return `words:${wording(segment.pieces, 'before')}:${wording(segment.pieces, 'after')}`
  return `rewrite:${segment.before}:${segment.after}`
}

/** How the changed words are marked: painted in their hues or not, and how strongly. */
interface Marks {
  paint: boolean
  emphasis?: number
}

/** A rewrite in the paragraph: the old sentences struck through, then the new ones; a held pane, its own side's. */
function Rewrite({segment, marks}: {segment: Extract<Segment, {kind: 'rewrite'}>; marks: Marks}) {
  const pane = useHeldPane()
  const sides = (pane ? [pane] : (['before', 'after'] as const)).filter(side => segment[side])
  return (
    <span className="pk-passage-rewrite" {...(pane ? {} : changedValue)}>
      <ChangedValueScope marked={!pane}>
        {sides.map((side, index) => (
          <Fragment key={side}>
            {index > 0 && ' '}
            <ValueMark change={side === 'before' ? 'removed' : 'added'} sign={false} {...marks}>
              <Prose>{segment[side]}</Prose>
            </ValueMark>
          </Fragment>
        ))}
      </ChangedValueScope>
    </span>
  )
}

/** One stretch of the paragraph, drawn inline. */
function DrawnSegment({segment, marks}: {segment: Segment; marks: Marks}) {
  if (segment.kind === 'count') {
    return (
      <span className="pk-passage-unchanged" {...{[contextAttribute]: ''}}>
        {unchanged(segment.count)}
      </span>
    )
  }
  if (segment.kind === 'words') return <DrawnProseDiff diff={segment.diff} {...marks} />
  return <Rewrite segment={segment} marks={marks} />
}

/**
 * A long prose passage that changed, drawn where it changed (the SDK's `passageDiff`), as one paragraph: each run of
 * changed sentences whole, with one unchanged sentence of context on each side (`context` sentences), and the
 * unchanged sentences around them counted in the flow ("… 4 sentences unchanged …") rather than drawn. A light edit
 * reads with its context word by word, the edit compared on its own so its context is never marked
 * (`proseDiffPieces`); a rewrite, where under half of the words survive, as the old sentences struck through, then the
 * new ones, rather than interleaved. Everything runs inline, one space apart, with no line break the passage doesn't
 * have. A sentence never ends inside inline code; `sentenceSplitter` splits sentences your own way (the SDK's
 * `SentenceSplitter`, such as `nlcstSplitter(ParseEnglish)`), else the nearest `SentenceSplitterProvider`'s or
 * `mountRenderer`'s. A held pane draws its own revision's sentences in
 * the same paragraph. Without `before`, or when nothing changed, it is the passage as `Prose`. For a short passage,
 * where every sentence fits, use `ProseDiff`.
 */
export function PassageDiff({
  before,
  after,
  context,
  emphasis,
  paint = true,
  sentenceSplitter,
}: {
  before?: string | undefined
  after: string
  /** Unchanged sentences drawn on each side of a change; the SDK's `passageContextSentences` (1) by default. */
  context?: number
  emphasis?: number
  /** Paints the changed words in their hues (the default); `false` marks them by their strike and words alone. */
  paint?: boolean
  /**
   * Splits the passages into sentences in place of the SDK's own rules (`SentenceSplitter`, such as
   * `nlcstSplitter(ParseEnglish)`); without it, the nearest `SentenceSplitterProvider`'s or `mountRenderer`'s
   * `sentenceSplitter` does (`useSentenceSplitter`). Pass the same splitter each time (the SDK's wrappers return the same
   * one for the same library), so the passages aren't compared again on every render.
   */
  sentenceSplitter?: SentenceSplitter | undefined
}) {
  const splitter = useSentenceSplitter(sentenceSplitter)
  const drawn = useMemo(() => {
    if (before === undefined || before === after) return undefined
    const options: PassageDiffOptions = {
      ...(context === undefined ? {} : {context}),
      ...(splitter === undefined ? {} : {sentenceSplitter: splitter}),
    }
    const diff = passageDiff(before, after, options)
    return diff.hunks.length ? segments(diff) : undefined
  }, [before, after, context, splitter])
  if (!drawn) return <Prose>{after}</Prose>
  const marks: Marks = {paint, ...(emphasis !== undefined ? {emphasis} : {})}
  return (
    <span className="pk-passage">
      {keyed(drawn, segmentKey).map(([key, segment], index) => (
        <Fragment key={key}>
          {index > 0 && ' '}
          <DrawnSegment segment={segment} marks={marks} />
        </Fragment>
      ))}
    </span>
  )
}
