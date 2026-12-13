// A word diff of two prose passages for drawing (`ProseDiff`): runs of kept, removed and added words, each a sequence
// of words and inline code as the passage sets them, or a rewrite where most of the passage changed.
import {proseSpans} from '@githubnext/projections-schemas'
import {proseDiffMaxTokens, proseKeptShare} from '../constants.js'
import {alignItems} from './list-diff.js'

/** A piece of a run: words, or inline code, as `Prose` would set it (its backticks gone, its escapes undone). */
export interface ProsePart {
  /** The piece's characters, as drawn. */
  text: string
  /** Whether the piece is inline code (set in the code font, wrapping only between its words). */
  code: boolean
}

/** One run of a prose word diff, ready to draw (`ProseDiff`). */
export interface ProseRun {
  /** Stable within the diff: the run's change and where it starts, in tokens, in the passage it belongs to. */
  key: string
  /** `same` for words both passages have, `removed` for words only Before has, `added` for words only After has. */
  op: 'same' | 'removed' | 'added'
  /** The run's words and inline code, in order: a run whose words are code on one side and not the other is a change. */
  parts: ProsePart[]
  /**
   * Whether a space is drawn before the run: an added run straight after the removed one it replaces, where neither
   * has a space between them (`that` replaced by `and a`), so the two never run together.
   */
  spaced: boolean
}

/** A word diff of two passages (`proseDiff`): runs, or a rewrite of the whole. */
export type ProseDiffResult = {kind: 'runs'; runs: ProseRun[]} | {kind: 'rewrite'; before: string; after: string}

/** A word, a run of spaces, or one punctuation character: what a prose diff compares. */
const tokenPattern = /\s+|[\p{L}\p{N}_]+|[^\s\p{L}\p{N}_]/gu
const wordCharacter = /[\p{L}\p{N}]/gu
const whitespaceOnly = /^\s+$/u
const startsWithSpace = /^\s/u
const endsWithSpace = /\s$/u
/** Marks a code token's key, so the same word in code and in words never matches. */
const codeKey = '\u0001'

/** How many letters and digits `text` has: what a diff keeps or changes, spaces and punctuation aside. */
const wordLength = (text: string) => text.match(wordCharacter)?.length ?? 0

/**
 * A passage's tokens as `Prose` reads it (`proseSpans`: backticks delimit code, an escaped or unclosed one is literal),
 * each a word, spaces or punctuation, words and code apart.
 */
export function proseTokens(passage: string): ProsePart[] {
  return proseSpans(passage).flatMap(span => (span.text.match(tokenPattern) ?? []).map(text => ({text, code: span.code})))
}

const keyOf = (part: ProsePart) => (part.code ? codeKey : '') + part.text
const partOf = (key: string): ProsePart => (key.startsWith(codeKey) ? {text: key.slice(1), code: true} : {text: key, code: false})
const textOf = (parts: readonly ProsePart[]) => parts.map(part => part.text).join('')

/** Parts with each run of neighbours in the same font joined: `gh`, ` `, `api` in code is one part. */
function joined(parts: readonly ProsePart[]): ProsePart[] {
  const out: ProsePart[] = []
  for (const part of parts) {
    const last = out.at(-1)
    if (last?.code === part.code) last.text += part.text
    else out.push({...part})
  }
  return out
}

/**
 * Whether a word diff keeps too little of its passages to read as runs: less than `proseKeptShare` of the shorter
 * one's word characters, so both wordings lost most of their words. Then the old passage struck through, followed by
 * the new one, reads better than fragments. A passage that only grew or shrank keeps its shorter wording whole, so it
 * reads as runs.
 */
export function isRewrite(kept: readonly ProsePart[], before: readonly ProsePart[], after: readonly ProsePart[]): boolean {
  return wordLength(textOf(kept)) < proseKeptShare * Math.min(wordLength(textOf(before)), wordLength(textOf(after)))
}

/** One step of a token alignment, its parts gathered: kept, removed or added. */
interface Gathered {
  op: ProseRun['op']
  parts: ProsePart[]
}

/**
 * The aligned tokens as runs, each stretch of changes gathered into one removed run then one added run: spaces kept
 * between two changes join both sides, so `the old way` → `a new path` reads as one change, not three interleaved ones.
 */
export function gatherChanges(steps: readonly {op: ProseRun['op']; part: ProsePart}[]): Gathered[] {
  const runs: Gathered[] = []
  const pending = {removed: [] as ProsePart[], added: [] as ProsePart[]}
  const flush = () => {
    if (pending.removed.length) runs.push({op: 'removed', parts: pending.removed})
    if (pending.added.length) runs.push({op: 'added', parts: pending.added})
    pending.removed = []
    pending.added = []
  }
  const changing = () => pending.removed.length > 0 || pending.added.length > 0
  steps.forEach((step, index) => {
    // A space both keep, between two changes (not the passage's last): part of both sides of one change.
    const between =
      step.op === 'same' && !step.part.code && whitespaceOnly.test(step.part.text) && changing() && steps[index + 1]?.op !== 'same'
    if (step.op === 'removed' || between) pending.removed.push(step.part)
    if (step.op === 'added' || between) pending.added.push(step.part)
    if (step.op !== 'same' || between) return
    flush()
    const last = runs.at(-1)
    if (last?.op === 'same') last.parts.push(step.part)
    else runs.push({op: 'same', parts: [step.part]})
  })
  flush()
  return runs
}

/**
 * A word diff of two prose passages for drawing: their tokens as `Prose` reads them (`proseTokens`) aligned, words and
 * code apart, so code that became words (or words that became code) is a change; each stretch of changes gathered into
 * one removed run then one added run (`gatherChanges`), spaced from the run it replaces (`ProseRun.spaced`) and keyed by
 * where it starts. A rewrite instead where the diff keeps too little (`isRewrite`), or the passages are too long to
 * compare (`proseDiffMaxTokens`).
 */
export function proseDiff(before: string, after: string): ProseDiffResult {
  const [was, now] = [proseTokens(before), proseTokens(after)]
  if (was.length > proseDiffMaxTokens || now.length > proseDiffMaxTokens) return {kind: 'rewrite', before, after}
  const steps = alignItems(was.map(keyOf), now.map(keyOf), proseDiffMaxTokens).map(step => ({op: step.op, part: partOf(step.text)}))
  const kept = steps.filter(step => step.op === 'same').map(step => step.part)
  if (isRewrite(kept, was, now)) return {kind: 'rewrite', before, after}
  const runs = gatherChanges(steps)
  const at = {before: 0, after: 0}
  return {
    kind: 'runs',
    runs: runs.map((run, index) => {
      const side = run.op === 'added' ? 'after' : 'before'
      const key = `${run.op}:${at[side]}`
      if (run.op !== 'added') at.before += run.parts.length
      if (run.op !== 'removed') at.after += run.parts.length
      const replaced = runs[index - 1]
      const spaced =
        run.op === 'added' &&
        replaced?.op === 'removed' &&
        !endsWithSpace.test(textOf(replaced.parts)) &&
        !startsWithSpace.test(textOf(run.parts))
      return {key, op: run.op, parts: joined(run.parts), spaced}
    }),
  }
}
