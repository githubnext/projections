// A passage diff: two versions of a passage of prose compared sentence by sentence (`passageDiff`), its changed
// sentences shown whole with a little unchanged context around them and the rest counted, so a long passage that
// changed in one place reads as that place. A light edit reads word by word; a rewrite, where little of the old wording
// survives, as the old sentences, then the new ones.
import {passageContextSentences, passageRewriteShare, sentenceAbbreviations} from '../constants.js'
import {alignSequences} from './align.js'
import {wordTokens} from './tokens.js'

/**
 * Where a sentence may end: after `.`, `!` or `?` (and any closing quotes or brackets) and the space after them, or
 * at a line break (`\n`, `\r\n` or a lone `\r`, as `splitLines` reads them) and the space after it. Only the last
 * mark of a run is matched (the sentence keeps the rest), so a long run of marks with no space after it never makes
 * the search backtrack.
 */
const sentenceEnd = /[.!?]["'”’)\]]*\s+|[\r\n]\s*/gu
/** A line break, which always ends a sentence in the default splitting. */
const lineBreak = /[\r\n]/u
/**
 * A dotted acronym or initialism without its last period ("U.S", "e.g", "a.m"), or a single capital (an initial, as in
 * "J. Smith"): its period never ends a sentence.
 */
const initialism = /^(?:\p{L}(?:\.\p{L})+|\p{Lu})$/u
/** What an abbreviation is spelled with: letters, and the periods inside it ("e.g"). */
const abbreviationCharacter = /[\p{L}.]/u
/** Space a splitter's boundary moves past, so a sentence keeps the space after it. */
const space = /\s/u
/** A word: a token with a letter or a digit, so spaces and punctuation don't count towards what a passage keeps. */
const wordCharacter = /[\p{L}\p{N}]/u

/**
 * Splits a passage into sentences in place of `sentenceTokens`' own rules. Make one from the library you use, with no
 * code of your own: `nlcstSplitter` for an nlcst parser (the parsers behind unified's retext, such as `parse-english`)
 * and `segmenterSplitter` for `Intl.Segmenter`:
 *
 * ```tsx
 * import {ParseEnglish} from 'parse-english'
 *
 * <PassageDiff before={was} after={now} sentenceSplitter={nlcstSplitter(ParseEnglish)} />
 * ```
 *
 * To split every passage a kit renderer draws the same way, pass it once, as `mountRenderer`'s `sentenceSplitter`; a
 * renderer without the kit binds it once with `passageText`.
 *
 * For any other library, write the function: given the passage, it returns the offsets where one sentence ends and the
 * next starts, as string indices (UTF-16 code units), from 0 to the passage's length. The ends of the passage (0 and its
 * length), and any offset in the space it starts with, mean nothing, so a list of sentence starts or of sentence ends
 * both work as they are, and order and repeats don't matter.
 *
 * The splitter marks boundaries rather than returning pieces, so the sentences always spell the passage exactly,
 * whitespace included. The SDK then keeps its own rules: a boundary in a run of space moves past it, so each sentence
 * keeps the space after it, and a boundary inside inline code (a backtick span, as `Prose` reads it) is dropped, so a
 * splitter needn't know about code spans. Line breaks end a sentence only where the splitter says so. An offset that
 * isn't a whole number from 0 to the passage's length breaks the contract, and `sentenceTokens` throws a `RangeError`
 * naming it rather than drawing a passage cut wrongly. Pass the same function each time (one declared once, at module
 * level), so `PassageDiff` doesn't compare its passages again on every render.
 */
export type SentenceSplitter = (text: string) => Iterable<number>

/**
 * The stretches of a passage that are inline code, as `[start, end)` offsets of their backticks: protocol prose's
 * code spans as `proseSpans` reads them (an escaped backtick is literal, and so is one never closed).
 */
function codeStretches(text: string): [number, number][] {
  const stretches: [number, number][] = []
  let opening = -1
  for (let index = 0; index < text.length; index++) {
    const character = text.charAt(index)
    const next = text.charAt(index + 1)
    if (character === '\\' && (next === '`' || next === '\\')) index++
    else if (character === '`' && opening < 0) opening = index
    else if (character === '`') {
      stretches.push([opening, index + 1])
      opening = -1
    }
  }
  return stretches
}

/** Whether the period (or other mark) a `sentenceEnd` match starts with ends a sentence, by the default rules. */
function endsSentence(text: string, match: RegExpExecArray): boolean {
  if (lineBreak.test(match[0]) || text.charAt(match.index) !== '.') return true
  // The word before the period. Space follows every match, so the words read back never overlap: one pass in all.
  // `sentenceAbbreviations` is read here, not at module load, where the bundled SDK may not have initialized it yet.
  let start = match.index
  while (abbreviationCharacter.test(text.charAt(start - 1))) start--
  const word = text.slice(start, match.index)
  return !initialism.test(word) && !sentenceAbbreviations.includes(word.toLowerCase())
}

/** The default splitting's sentence ends, in order: each after its mark or line break and the space after it. */
function* defaultEnds(text: string): Generator<number> {
  for (const match of text.matchAll(sentenceEnd)) {
    if (endsSentence(text, match)) yield match.index + match[0].length
  }
}

/** A splitter's boundaries as sentence ends, in order, each moved past any space it is in; throws on a bad offset. */
function splitterEnds(text: string, splitter: SentenceSplitter): number[] {
  const offsets = [...splitter(text)]
  for (const offset of offsets) {
    if (!Number.isInteger(offset) || offset < 0 || offset > text.length) {
      throw new RangeError(
        `A sentence splitter returned ${String(offset)}: a boundary must be a whole number from 0 to the passage's length (${String(text.length)})`,
      )
    }
  }
  // The passage's ends, and any boundary in the space it starts with, mark no sentence: dropped before space is passed.
  const leading = text.length - text.trimStart().length
  const inside = offsets.filter(offset => offset > leading && offset < text.length).toSorted((a, b) => a - b)
  // Sorted, an offset before the last end moved lies in the same run of space, so each character is passed once.
  let end = 0
  return inside.map(offset => {
    end = Math.max(offset, end)
    while (end < text.length && space.test(text.charAt(end))) end++
    return end
  })
}

/**
 * Splits a passage of prose into its sentences, each with the space after it, so they spell the passage, never ending
 * one inside inline code (a backtick span, as `Prose` reads it), so `` `a.b` `` stays one sentence's. By default a
 * sentence ends at a line break, or after `.`, `!` or `?` and a space, except after a dotted acronym or initialism
 * ("e.g.", "i.e.", "U.S."), a single capital's initial ("J. Smith") or a known abbreviation ("etc.", "vs.", "Dr.",
 * "Mr.", "Mrs."). A
 * `splitter` (`SentenceSplitter`) decides the boundaries instead, under the same code-span and spacing rules.
 */
export function sentenceTokens(text: string, splitter?: SentenceSplitter): string[] {
  const code = codeStretches(text)
  // The code stretches and the ends are both in order, so one cursor walks the stretches once.
  let next = 0
  const inCode = (offset: number) => {
    while ((code[next]?.[1] ?? Infinity) <= offset) next++
    const [start = Infinity] = code[next] ?? []
    return offset > start
  }
  const sentences: string[] = []
  let start = 0
  for (const end of splitter ? splitterEnds(text, splitter) : defaultEnds(text)) {
    if (end <= start || end >= text.length || inCode(end)) continue
    sentences.push(text.slice(start, end))
    start = end
  }
  if (start < text.length) sentences.push(text.slice(start))
  return sentences
}

/** A passage's words: the tokens of a word diff (`wordTokens`) with a letter or a digit. */
const passageWords = (text: string) => wordTokens(text).filter(token => wordCharacter.test(token))

/**
 * The share of the longer passage's words that both keep, in order (their longest common subsequence of words): 1 for
 * the same words, 0 when they share none or either has none. Spaces and punctuation don't count. Passages too far
 * apart to compare within `alignSequences`' default limits keep only the words they start and end with.
 */
export function keptShare(before: string, after: string): number {
  const a = passageWords(before)
  const b = passageWords(after)
  if (!a.length || !b.length) return 0
  const kept = alignSequences(a, b, String, {trim: true}).steps.filter(step => step.op === 'same').length
  return kept / Math.max(a.length, b.length)
}

/** One part of a passage diff's hunk: unchanged sentences drawn for context, or a change. */
export type PassagePart =
  | {
      op: 'same'
      /** The unchanged sentences as the passage before has them, with the space after them there. */
      before: string
      /** The unchanged sentences as the passage after has them, with the space after them there. */
      after: string
    }
  | {
      op: 'changed'
      /** The sentences the passage before has here; empty where sentences were only added. */
      before: string
      /** The sentences the passage after has here; empty where sentences were only removed. */
      after: string
      /**
       * Whether so little of the old wording survives (`keptShare` below the rewrite share) that the change reads
       * better as the old sentences, then the new ones, than as words struck and inserted.
       */
      rewrite: boolean
    }

/** A stretch of a passage diff that is drawn: changes, with the unchanged sentences around them for context. */
export interface PassageHunk {
  /** How many unchanged sentences come between the previous hunk (or the passage's start) and this one, not drawn. */
  earlier: number
  /** The hunk in reading order: its context and any unchanged sentences between its changes, and its changes. */
  parts: PassagePart[]
}

/** Two versions of a passage compared sentence by sentence (`passageDiff`). */
export interface PassageDiffResult {
  /** The changed stretches, in order; none when no sentence changed. */
  hunks: PassageHunk[]
  /** How many unchanged sentences come after the last hunk, not drawn: every sentence, when none changed. */
  later: number
}

/** How a passage diff reads: how much context it draws, and where a change becomes a rewrite. */
export interface PassageDiffOptions {
  /** Unchanged sentences drawn on each side of a change, for context. Defaults to `passageContextSentences`. */
  context?: number
  /**
   * The share of the longer side's words a change must keep (`keptShare`) to read word by word; below it, it is a
   * rewrite. Defaults to `passageRewriteShare`.
   */
  rewriteShare?: number
  /**
   * Splits each passage into sentences in place of `sentenceTokens`' own rules (a `SentenceSplitter`, such as
   * `nlcstSplitter(ParseEnglish)`). Code spans and the space after a sentence keep the SDK's rules either way.
   */
  sentenceSplitter?: SentenceSplitter
}

/** A run of aligned sentences: one both versions keep, or a stretch of changes, the sentences removed and added. */
type Stretch = {same: {before: string; after: string}} | {removed: string[]; added: string[]}

/**
 * Two versions of a passage of prose compared sentence by sentence (`sentenceTokens`, with `sentenceSplitter` when
 * given, aligned by `alignSequences`):
 * each run of changed sentences whole, with `context` unchanged sentences on each side of it, in hunks; the unchanged
 * sentences between and around them counted rather than drawn. Runs whose context would meet share a hunk, so no count
 * is ever 0. Sentences compare without the space after them, so a sentence that only moved to the passage's end is the
 * same sentence. A change keeping under `rewriteShare` of the longer side's words is a rewrite (`PassagePart`).
 */
export function passageDiff(before: string, after: string, options: PassageDiffOptions = {}): PassageDiffResult {
  const context = options.context ?? passageContextSentences
  const rewriteShare = options.rewriteShare ?? passageRewriteShare
  const a = sentenceTokens(before, options.sentenceSplitter)
  const b = sentenceTokens(after, options.sentenceSplitter)
  const stretches: Stretch[] = []
  for (const step of alignSequences(a, b, sentence => sentence.trim(), {trim: true}).steps) {
    if (step.op === 'same') {
      stretches.push({same: {before: a[step.before] ?? '', after: b[step.after] ?? ''}})
      continue
    }
    let changes = stretches.at(-1)
    if (!changes || 'same' in changes) stretches.push((changes = {removed: [], added: []}))
    if (step.op === 'removed') changes.removed.push(a[step.before] ?? '')
    else changes.added.push(b[step.after] ?? '')
  }
  const shown = nearChanges(stretches, context)
  const hunks: PassageHunk[] = []
  let hidden = 0
  let hunk: PassageHunk | undefined
  stretches.forEach((stretch, index) => {
    if (!shown[index]) {
      hunk = undefined
      hidden++
      return
    }
    if (!hunk) {
      hunk = {earlier: hidden, parts: []}
      hunks.push(hunk)
      hidden = 0
    }
    hunk.parts.push(passagePart(stretch, rewriteShare))
  })
  return {hunks, later: hidden}
}

/** For each stretch, whether a change is within `context` stretches of it (a change itself among them): it is drawn. */
function nearChanges(stretches: readonly Stretch[], context: number): boolean[] {
  const near = stretches.map(() => false)
  // Each stretch's distance from the nearest change before it, then after it.
  let since = Infinity
  stretches.forEach((stretch, index) => {
    since = 'removed' in stretch ? 0 : since + 1
    near[index] = since <= context
  })
  let until = Infinity
  for (let index = stretches.length - 1; index >= 0; index--) {
    until = 'removed' in (stretches[index] ?? {}) ? 0 : until + 1
    if (until <= context) near[index] = true
  }
  return near
}

/** A stretch as a hunk's part: unchanged text, or a change, a rewrite where it keeps too little. */
function passagePart(stretch: Stretch, rewriteShare: number): PassagePart {
  if ('same' in stretch) return {op: 'same', ...stretch.same}
  const before = stretch.removed.join('')
  const after = stretch.added.join('')
  const rewrite = before.trim() !== '' && after.trim() !== '' && keptShare(before, after) < rewriteShare
  return {op: 'changed', before, after, rewrite}
}

/** `sentenceTokens` and `passageDiff` with a renderer's passage options bound once (`passageText`). */
export interface PassageText {
  /** Splits a passage into its sentences (`sentenceTokens`) with the bound `sentenceSplitter`, or the SDK's rules. */
  sentenceTokens: (text: string) => string[]
  /** Compares two versions of a passage (`passageDiff`) with the bound options; options given here win. */
  passageDiff: (before: string, after: string, options?: PassageDiffOptions) => PassageDiffResult
}

/**
 * `sentenceTokens` and `passageDiff` with a renderer's passage options, such as its `sentenceSplitter`, bound once: for
 * a renderer without the kit (a kit renderer passes `mountRenderer` its `sentenceSplitter` instead). Make it once, at
 * module level, and use its functions wherever the renderer splits or compares passages:
 *
 * ```ts
 * import {ParseEnglish} from 'parse-english'
 *
 * export const passages = passageText({sentenceSplitter: nlcstSplitter(ParseEnglish)})
 * ```
 *
 * Nothing is shared between renderers or kept anywhere else: each `PassageText` holds only the options it was given.
 */
export function passageText(options: PassageDiffOptions): PassageText {
  const bound = {...options}
  return {
    sentenceTokens: text => sentenceTokens(text, bound.sentenceSplitter),
    passageDiff: (before, after, more = {}) => passageDiff(before, after, {...bound, ...more}),
  }
}
