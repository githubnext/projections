// Word diffs: of two generated passages (generated.ts; docs/design/generated-values.md), and of two passages of
// protocol prose (`proseWordDiff`), such as a renderer's details.
import {proseSpans} from '@githubnext/projections-schemas'
import {maxTokens} from '../constants.js'
import {alignSequences, type AlignLimits} from './align.js'
import {alignedItems} from './steps.js'
import {wordTokens} from './tokens.js'

/** One run of a word diff: text both passages share, or text only one has. */
export interface WordRun {
  /** The run's text, never empty: the `same` and `removed` runs spell `before`, the `same` and `added` runs `after`. */
  text: string
  /** `same` for text both passages have, `removed` for text only `before` has, `added` for text only `after` has. */
  op: 'same' | 'removed' | 'added'
}

/** No limit on the search: the token cap (`maxTokens`) bounds a word diff's work already, so it is always minimal. */
const unlimited: AlignLimits = {budget: Infinity, maxDistance: Infinity}

/**
 * Two token lists aligned in reading order (`alignSequences`): each token with its op, `same` or only one list's,
 * removed tokens before the added ones that replace them. Tokens are compared by `key`.
 */
function alignTokens<T>(a: readonly T[], b: readonly T[], key: (token: T) => string): {token: T; op: WordRun['op']}[] {
  return alignedItems(a, b, alignSequences(a, b, key, unlimited).steps).map(({item, op}) => ({token: item, op}))
}

/**
 * A word diff of two passages, as runs in reading order (removed text before the text that replaced it), or
 * `undefined` when either is too long to compare. Words, spaces and punctuation are the tokens.
 */
export function wordDiff(before: string, after: string): WordRun[] | undefined {
  const a = wordTokens(before)
  const b = wordTokens(after)
  if (a.length > maxTokens || b.length > maxTokens) return undefined
  const runs: WordRun[] = []
  for (const {token, op} of alignTokens(a, b, word => word)) {
    const last = runs.at(-1)
    if (last?.op === op) last.text += token
    else runs.push({text: token, op})
  }
  return runs
}

/** One run of a prose word diff (`proseWordDiff`): its words, or one inline code span, and whether it is code. */
export interface ProseWordRun extends WordRun {
  /** Whether the run is inline code (a backtick span of the prose, its backticks gone), set in the code font. */
  code: boolean
  /**
   * Set on the first added run of a change that replaces removed text when neither has a space between them: draw a
   * space before it, outside its mark, so the new words don't run into the old ones.
   */
  spaced?: true
}

/** One token of a passage of prose: a word, a space or a mark, or one inline code span whole. */
interface ProseToken {
  text: string
  code: boolean
}

/** A passage of protocol prose as tokens: each inline code span whole, the text between it in words. */
const proseTokens = (text: string): ProseToken[] =>
  proseSpans(text).flatMap((span): ProseToken[] =>
    span.code ? [{text: span.text, code: true}] : wordTokens(span.text).map(word => ({text: word, code: false})),
  )

/** Whether a token is only space, which joins two changes on either side of it into one. */
const blank = (token: ProseToken) => !token.code && token.text.trim() === ''

/**
 * Aligned tokens as runs, each stretch of changes gathered into its removed runs then its added runs: a space kept
 * between two changes joins both sides, so `the old way` → `a new path` reads as one change, not three interleaved
 * ones. Adjacent tokens of one op and font join into one run; a code span is a run of its own.
 */
function gatherRuns(steps: readonly {token: ProseToken; op: WordRun['op']}[]): ProseWordRun[] {
  const runs: ProseWordRun[] = []
  const push = (into: ProseWordRun[], token: ProseToken, op: WordRun['op']) => {
    const last = into.at(-1)
    if (last?.op === op && !last.code && !token.code) last.text += token.text
    else into.push({text: token.text, op, code: token.code})
  }
  let removed: ProseWordRun[] = []
  let added: ProseWordRun[] = []
  const flush = () => {
    const [last, first] = [removed.at(-1), added[0]]
    if (last && first && !/\s$/u.test(last.text) && !/^\s/u.test(first.text)) first.spaced = true
    runs.push(...removed, ...added)
    removed = []
    added = []
  }
  for (const [index, {token, op}] of steps.entries()) {
    const changing = removed.length > 0 || added.length > 0
    const next = steps[index + 1]
    if (op === 'removed') push(removed, token, op)
    else if (op === 'added') push(added, token, op)
    else if (changing && blank(token) && next !== undefined && next.op !== 'same') {
      push(removed, token, 'removed')
      push(added, token, 'added')
    } else {
      flush()
      push(runs, token, op)
    }
  }
  flush()
  return runs
}

/**
 * A word diff of two passages of protocol prose (inline code in backtick spans, as `proseSpans` reads them), as runs
 * in reading order, or `undefined` when either is too long to compare. Each code span is one token, compared whole and
 * with its font, so code that became words (or words code) is a change; the text between them is compared word by word.
 * Changes separated only by spaces gather into one, removed then added (`gatherRuns`), and an added run that would
 * touch the removed text it replaces says it needs a space before it (`spaced`). Runs carry their text without
 * backticks, for a host to set code in its code font.
 */
export function proseWordDiff(before: string, after: string): ProseWordRun[] | undefined {
  const a = proseTokens(before)
  const b = proseTokens(after)
  if (a.length > maxTokens || b.length > maxTokens) return undefined
  return gatherRuns(alignTokens(a, b, piece => `${piece.code ? '\u0001' : ''}${piece.text}`))
}
