// A changed passage of prose drawn where it changed (`PassageDiff`): the SDK's sentence-level `passageDiff`, its light
// edits drawn word by word, each edit compared on its own (`proseDiffPieces`), and its rewrites as the old sentences, then the new ones.
import {useMemo} from 'react'
import {changedValue, contextAttribute, keyed, passageDiff, type PassageDiffResult} from '@githubnext/projections-renderer-sdk/presentation'
import {Prose} from './components.js'
import {Stack} from './layout-components.js'
import {proseDiffPieces, type ProseDiffResult, type ProsePiece} from '../diff/prose-diff.js'
import {DrawnProseDiff} from './prose-diff.js'
import {useHeldPane} from './shell/frame.js'
import {Text} from './type.js'
import {ValueMark} from './value-mark.js'

/** Where unchanged sentences not drawn are: before the first change, between two, or after the last. */
type Where = 'earlier' | 'between' | 'later'

/**
 * One line of a drawn passage diff: a count of unchanged sentences, a passage read word by word (its pieces, each
 * unchanged or a light edit, `proseDiffPieces`), or a rewrite.
 */
type Row =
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

/** A row's two wordings, whole. */
const wording = (pieces: readonly ProsePiece[], side: 'before' | 'after') => pieces.map(piece => piece[side]).join('')

/** The word before "sentences unchanged" for each place a count can be: "3 earlier sentences unchanged". */
const countWords: Record<Where, string> = {earlier: ' earlier', between: '', later: ' more'}

/** A count of unchanged sentences not drawn, in words: "1 sentence unchanged", "4 more sentences unchanged". */
const unchanged = (count: number, where: Where) =>
  `${String(count)}${countWords[where]} ${count === 1 ? 'sentence' : 'sentences'} unchanged`

/**
 * A passage diff as the lines it draws: each hunk's unchanged sentences and light edits read word by word as one
 * passage, kept as its pieces so only the edits are compared, each rewrite on its own, and the unchanged sentences
 * around the hunks counted.
 */
function rows(diff: PassageDiffResult): Row[] {
  const lines: Row[] = []
  diff.hunks.forEach((hunk, index) => {
    if (hunk.earlier > 0) lines.push({kind: 'count', count: hunk.earlier, where: index === 0 ? 'earlier' : 'between'})
    let pieces: ProsePiece[] = []
    const flush = () => {
      if (pieces.some(piece => piece.before.trim() || piece.after.trim())) {
        const drawn = trimmed(pieces)
        lines.push({kind: 'words', pieces: drawn, diff: proseDiffPieces(drawn)})
      }
      pieces = []
    }
    for (const part of hunk.parts) {
      if (part.op !== 'same' && part.rewrite) {
        flush()
        lines.push({kind: 'rewrite', before: part.before.trim(), after: part.after.trim()})
      } else {
        pieces.push({before: part.before, after: part.after, changed: part.op !== 'same'})
      }
    }
    flush()
  })
  if (diff.later > 0) lines.push({kind: 'count', count: diff.later, where: 'later'})
  return lines
}

/** A row's key: what it draws, so it stays with its line as others come and go. */
function rowKey(row: Row): string {
  if (row.kind === 'count') return `count:${row.where}:${String(row.count)}`
  if (row.kind === 'words') return `words:${wording(row.pieces, 'before')}:${wording(row.pieces, 'after')}`
  return `rewrite:${row.before}:${row.after}`
}

/**
 * A long prose passage that changed, drawn where it changed (the SDK's `passageDiff`): each run of changed sentences
 * whole, with one unchanged sentence of context on each side (`context` sentences), and the unchanged sentences around
 * them counted ("4 earlier sentences unchanged", "2 more sentences unchanged") rather than drawn or cut to an
 * ellipsis. A light edit reads with its context as one passage, word by word, the edit compared on its own so its
 * context is never marked (`proseDiffPieces`); a rewrite, where under
 * half of the words survive, as the old sentences struck through, then the new ones, rather than interleaved. A
 * sentence never ends inside inline code. A held pane draws its own revision's sentences. Without `before`, or when
 * nothing changed, it is the passage as `Prose`. For a short passage, where every sentence fits, use `ProseDiff`.
 */
export function PassageDiff({
  before,
  after,
  context,
  emphasis,
  paint = true,
}: {
  before?: string | undefined
  after: string
  /** Unchanged sentences drawn on each side of a change; the SDK's `passageContextSentences` (1) by default. */
  context?: number
  emphasis?: number
  /** Paints the changed words in their hues (the default); `false` marks them by their strike and words alone. */
  paint?: boolean
}) {
  const pane = useHeldPane()
  const drawn = useMemo(() => {
    if (before === undefined || before === after) return undefined
    const diff = passageDiff(before, after, context === undefined ? {} : {context})
    return diff.hunks.length ? rows(diff) : undefined
  }, [before, after, context])
  if (!drawn) return <Prose>{after}</Prose>
  const marks = {paint, ...(emphasis !== undefined ? {emphasis} : {})}
  return (
    <Stack gap={1}>
      {keyed(drawn, rowKey).map(([key, row]) => {
        if (row.kind === 'count') {
          return (
            <span key={key} {...{[contextAttribute]: ''}}>
              <Text variant="meta">{unchanged(row.count, row.where)}</Text>
            </span>
          )
        }
        // Each row one element, so the stack lays out rows, not the runs and code spans a row's text is drawn in.
        if (row.kind === 'words') {
          return (
            <span key={key} className="pk-passage-words">
              <DrawnProseDiff diff={row.diff} {...marks} />
            </span>
          )
        }
        // A rewrite: the old sentences struck through, then the new ones; a held pane, its own side's.
        const sides = pane ? [pane] : (['before', 'after'] as const)
        return (
          <span key={key} className="pk-passage-rewrite" {...(pane ? {} : changedValue)}>
            {sides.map(side =>
              row[side] ? (
                <span key={side}>
                  <ValueMark change={side === 'before' ? 'removed' : 'added'} sign={false} {...marks}>
                    <Prose>{row[side]}</Prose>
                  </ValueMark>
                </span>
              ) : null,
            )}
          </span>
        )
      })}
    </Stack>
  )
}
