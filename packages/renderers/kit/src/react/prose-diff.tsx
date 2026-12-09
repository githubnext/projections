// A changed prose passage as a word diff (`ProseDiff`), on the kit's change marks (`ValueMark`).
import {Fragment, useMemo, type ReactNode} from 'react'
import {changedValue} from '@githubnext/projections-renderer-sdk/presentation'
import {proseDiff, type ProseDiffResult, type ProseRun} from '../diff/prose-diff.js'
import {Prose} from './components.js'
import {useHeldPane} from './shell/frame.js'
import {ValueMark} from './value-mark.js'

/** The runs a held pane draws: its own revision's words, the other side's left out. */
const paneRuns: Record<'before' | 'after', (run: ProseRun) => boolean> = {
  before: run => run.op !== 'added',
  after: run => run.op !== 'removed',
}

/**
 * A prose passage that changed, as a word diff: the words both revisions have as they are, words only Before has
 * struck through in the removed hue, and words only After has in the added hue, each run fading with `emphasis` (or
 * the item's around it) and said in words. Inline code (backtick spans, as `Prose` sets them) stays code on each side,
 * a run that replaces another is spaced from it, and where most of the passage changed (`proseDiff`) the old passage
 * is struck through whole, followed by the new one. A held pane draws its own revision, marking only its side's
 * changes in their hue. Without `before`, or when nothing changed, it is the passage as `Prose`. No run is signed: an
 * item that holds it states its change (a `ValueList` line's sign), and the passage itself is never boxed or filled,
 * so whatever holds it stays neutral.
 */
export function ProseDiff({before, after, emphasis}: {before?: string | undefined; after: string; emphasis?: number}) {
  const pane = useHeldPane()
  const diff = useMemo(() => (before === undefined || before === after ? undefined : proseDiff(before, after)), [before, after])
  if (!diff) return <Prose>{after}</Prose>
  const mark = (change: 'added' | 'removed', text: string) => (
    <ValueMark change={change} sign={false} {...(emphasis !== undefined ? {emphasis} : {})}>
      <Prose>{text}</Prose>
    </ValueMark>
  )
  if (pane) return <PaneSide diff={diff} pane={pane} mark={mark} />
  // Outside a held pane, the passage shows what changed in it (`changedValue`, the changes-shown check).
  return (
    <span className="pk-prose-diff" {...changedValue}>
      {diff.kind === 'rewrite' ? (
        <>
          {mark('removed', diff.before)} {mark('added', diff.after)}
        </>
      ) : (
        diff.runs.map(run => (
          <Fragment key={run.key}>
            {run.spaced && ' '}
            {run.op === 'same' ? <Prose>{run.text}</Prose> : <Changed run={run} mark={mark} />}
          </Fragment>
        ))
      )}
    </span>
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
  mark: (change: 'added' | 'removed', text: string) => ReactNode
}) {
  const change = pane === 'before' ? 'removed' : 'added'
  if (diff.kind === 'rewrite') return mark(change, diff[pane])
  return (
    <>
      {diff.runs.filter(paneRuns[pane]).map(run => (
        <Fragment key={run.key}>{run.op === 'same' ? <Prose>{run.text}</Prose> : mark(change, run.text)}</Fragment>
      ))}
    </>
  )
}

/**
 * A changed run in the diff, in its hue: a removed run's trailing spaces are drawn after its strike, not in it, so the
 * line through the words stops where they do and the words that replace them start a space later.
 */
function Changed({run, mark}: {run: ProseRun; mark: (change: 'added' | 'removed', text: string) => ReactNode}) {
  if (run.op === 'same') return <Prose>{run.text}</Prose>
  const struck = run.op === 'removed' ? run.text.trimEnd() : run.text
  return (
    <>
      {mark(run.op, struck)}
      {run.text.slice(struck.length)}
    </>
  )
}
