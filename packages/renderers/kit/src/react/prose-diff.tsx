// A changed prose passage as a word diff (`ProseDiff`), on the kit's change marks (`ValueMark`).
import {Fragment, useMemo, type ReactNode} from 'react'
import {changedValue, identifier, keyed} from '@githubnext/projections-renderer-sdk/presentation'
import {proseDiff, type ProseDiffResult, type ProsePart, type ProseRun} from '../diff/prose-diff.js'
import {BreakableText} from './breakable.js'
import {Prose} from './components.js'
import {useHeldPane} from './shell/frame.js'
import {ValueMark} from './value-mark.js'
import {ChangedValueScope} from './changed-text.js'

/** The runs a held pane draws: its own revision's words, the other side's left out. */
const paneRuns: Record<'before' | 'after', (run: ProseRun) => boolean> = {
  before: run => run.op !== 'added',
  after: run => run.op !== 'removed',
}

/** What a changed run is drawn from: its parts, or a whole passage (a rewrite's), as `Prose` reads it. */
type Content = readonly ProsePart[] | string

/** A run's words and inline code, as `Prose` sets them: code as an identifier, wrapping only between its words. */
function Parts({parts}: {parts: readonly ProsePart[]}) {
  return keyed(
    parts.map((part, index) => ({...part, index})),
    part => `${String(part.index)}:${part.code ? 'code' : 'text'}`,
  ).map(([key, part]) =>
    part.code ? (
      <code key={key} className="pk-code" {...identifier}>
        <BreakableText text={part.text} />
      </code>
    ) : (
      <Fragment key={key}>{part.text}</Fragment>
    ),
  )
}

/** Content drawn: parts as `Parts`, a passage as `Prose`. */
const drawn = (content: Content) => (typeof content === 'string' ? <Prose>{content}</Prose> : <Parts parts={content} />)

/**
 * A removed run's parts with the spaces it ends in apart (`trailing`): they are drawn after its strike, not in it, so
 * the line through the words stops where they do and the words that replace them start a space later.
 */
function struckParts(parts: readonly ProsePart[]): {struck: ProsePart[]; trailing: string} {
  const last = parts.at(-1)
  if (!last || last.code) return {struck: [...parts], trailing: ''}
  const text = last.text.trimEnd()
  const trailing = last.text.slice(text.length)
  return {struck: [...parts.slice(0, -1), ...(text ? [{text, code: false}] : [])], trailing}
}

/**
 * A prose passage that changed, as a word diff: the words both revisions have as they are, words only Before has
 * struck through in the removed hue, and words only After has in the added hue, each run fading with `emphasis` (or
 * the item's around it) and said in words. Inline code is code on each side as `Prose` reads it (escaped and unclosed
 * backticks literal), and code that became words, or words that became code, is a change. A run that replaces another
 * is spaced from it, and where most of the passage changed (`proseDiff`) the old passage is struck through whole,
 * followed by the new one. A held pane draws its own revision, marking only its side's changes in their hue. Without
 * `before`, or when nothing changed, it is the passage as `Prose`. No run is signed: an item that holds it states its
 * change (a `ValueList` line's sign), and the passage itself is never boxed or filled, so whatever holds it stays
 * neutral.
 */
export function ProseDiff({
  before,
  after,
  emphasis,
  paint = true,
}: {
  before?: string | undefined
  after: string
  emphasis?: number
  /**
   * Paints the changed words in their hues (the default); `false` marks them by their strike and words alone
   * (`ValueMark`'s `paint`), for a passage in an item already marked around it.
   */
  paint?: boolean
}) {
  const diff = useMemo(() => (before === undefined || before === after ? undefined : proseDiff(before, after)), [before, after])
  if (!diff) return <Prose>{after}</Prose>
  return <DrawnProseDiff diff={diff} paint={paint} {...(emphasis !== undefined ? {emphasis} : {})} />
}

/**
 * A prose diff already computed (`proseDiff`, or `proseDiffPieces` for a passage diffed in pieces), drawn as `ProseDiff`
 * draws one: its runs marked in their hues, or a rewrite struck through then followed, a held pane drawing its own side.
 */
export function DrawnProseDiff({diff, emphasis, paint = true}: {diff: ProseDiffResult; emphasis?: number; paint?: boolean}) {
  const pane = useHeldPane()
  const mark = (change: 'added' | 'removed', content: Content) => (
    <ValueMark change={change} sign={false} paint={paint} {...(emphasis !== undefined ? {emphasis} : {})}>
      {drawn(content)}
    </ValueMark>
  )
  if (pane) return <PaneSide diff={diff} pane={pane} mark={mark} />
  // Outside a held pane, the passage shows what changed in it (`changedValue`, the changes-shown check).
  return (
    <span className="pk-prose-diff" {...changedValue}>
      <ChangedValueScope>
        {diff.kind === 'rewrite' ? (
          <>
            {mark('removed', diff.before)} {mark('added', diff.after)}
          </>
        ) : (
          diff.runs.map(run => (
            <Fragment key={run.key}>
              {run.spaced && ' '}
              <Run run={run} mark={mark} />
            </Fragment>
          ))
        )}
      </ChangedValueScope>
    </span>
  )
}

/** One run in the diff: kept words as they are, a change in its hue, a removed run's trailing spaces after its strike. */
function Run({run, mark}: {run: ProseRun; mark: (change: 'added' | 'removed', content: Content) => ReactNode}) {
  if (run.op === 'same') return <Parts parts={run.parts} />
  if (run.op === 'added') return mark('added', run.parts)
  const {struck, trailing} = struckParts(run.parts)
  return (
    <>
      {mark('removed', struck)}
      {trailing}
    </>
  )
}

/** A held pane's side of a prose diff: its own wording, whole and marked where rewritten, else its runs (`paneRuns`). */
function PaneSide({
  diff,
  pane,
  mark,
}: {
  diff: ProseDiffResult
  pane: 'before' | 'after'
  mark: (change: 'added' | 'removed', content: Content) => ReactNode
}) {
  const change = pane === 'before' ? 'removed' : 'added'
  if (diff.kind === 'rewrite') return mark(change, diff[pane])
  return (
    <>
      {diff.runs.filter(paneRuns[pane]).map(run => (
        <Fragment key={run.key}>{run.op === 'same' ? <Parts parts={run.parts} /> : mark(change, run.parts)}</Fragment>
      ))}
    </>
  )
}
