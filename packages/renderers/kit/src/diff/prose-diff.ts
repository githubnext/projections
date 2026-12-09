// A word diff of two prose passages for drawing (`ProseDiff`): runs of kept, removed and added words, each with its
// inline code balanced, or a rewrite where most of the passage changed.
import {wordDiff, type WordRun} from '@githubnext/projections-renderer-sdk/presentation'
import {proseKeptShare} from '../constants.js'

/** One run of a prose word diff, ready to draw as prose (`Prose`). */
export interface ProseRun {
  /** Stable within the diff: the run's change and where it starts in the passage it belongs to. */
  key: string
  /** `same` for words both passages have, `removed` for words only Before has, `added` for words only After has. */
  op: WordRun['op']
  /**
   * The run's words as prose: inline code (backtick spans) is closed at the run's end and opened again at its start
   * where a span crosses into the next or from the last run, so each run sets its code as the whole passage does.
   */
  text: string
  /**
   * Whether a space is drawn before the run: an added run straight after the removed one it replaces, where neither
   * has a space between them (`that` replaced by `and a`), so the two never run together.
   */
  spaced: boolean
}

/** A word diff of two passages (`proseDiff`): runs, or a rewrite of the whole. */
export type ProseDiffResult = {kind: 'runs'; runs: ProseRun[]} | {kind: 'rewrite'; before: string; after: string}

const wordCharacter = /[\p{L}\p{N}]/gu
const whitespaceOnly = /^\s+$/u
const startsWithSpace = /^\s/u
const endsWithSpace = /\s$/u

/** How many letters and digits `text` has: what a diff keeps or changes, spaces and punctuation aside. */
const wordLength = (text: string) => text.match(wordCharacter)?.length ?? 0

/**
 * Whether a word diff keeps too little of its passages to read as runs: less than `proseKeptShare` of the shorter
 * one's word characters, so both wordings lost most of their words. Then the old passage struck through, followed by
 * the new one, reads better than fragments. A passage that only grew or shrank keeps its shorter wording whole, so it
 * reads as runs.
 */
export function isRewrite(runs: readonly WordRun[], before: string, after: string): boolean {
  const kept = runs.filter(run => run.op === 'same').reduce((sum, run) => sum + wordLength(run.text), 0)
  return kept < proseKeptShare * Math.min(wordLength(before), wordLength(after))
}

/**
 * The runs with each stretch of changes gathered into one removed run then one added run: spaces kept between two
 * changes join both sides, so `the old way` → `a new path` reads as one change, not three interleaved ones.
 */
export function gatherChanges(runs: readonly WordRun[]): WordRun[] {
  const gathered: WordRun[] = []
  let removed = ''
  let added = ''
  const flush = () => {
    if (removed !== '') gathered.push({op: 'removed', text: removed})
    if (added !== '') gathered.push({op: 'added', text: added})
    removed = ''
    added = ''
  }
  runs.forEach((run, index) => {
    const between = run.op === 'same' && whitespaceOnly.test(run.text) && (removed !== '' || added !== '') && index < runs.length - 1
    if (run.op === 'removed' || between) removed += run.text
    if (run.op === 'added' || between) added += run.text
    if (run.op === 'same' && !between) {
      flush()
      gathered.push(run)
    }
  })
  flush()
  return gathered
}

/** How many backticks `text` has: an odd count opens or closes a code span. */
const ticks = (text: string) => text.split('\x60').length - 1

const emptyCode = '\x60\x60'

/**
 * Each run's text with its inline code balanced: a run that starts inside a code span on its passage's side (`same`
 * runs are on both) opens one, and a run that ends inside one closes it, so `Prose` sets each run's code as the whole
 * passage does. A span that would hold nothing (a run that starts with the tick closing the last run's span, or ends
 * with one opening the next's) is left out.
 */
export function balanceCode(runs: readonly WordRun[]): string[] {
  const open = {before: false, after: false}
  return runs.map(run => {
    const side = run.op === 'added' ? 'after' : 'before'
    const starts = open[side]
    const ends = ticks(run.text) % 2 === 1 ? !starts : starts
    if (run.op !== 'added') open.before = ends
    if (run.op !== 'removed') open.after = ends
    let text = `${starts ? '\x60' : ''}${run.text}${ends ? '\x60' : ''}`
    if (starts && text.startsWith(emptyCode)) text = text.slice(emptyCode.length)
    if (ends && text.endsWith(emptyCode)) text = text.slice(0, -emptyCode.length)
    return text
  })
}

/**
 * A word diff of two prose passages for drawing: runs of kept, removed and added words, each stretch of changes
 * gathered into one removed run then one added run (`gatherChanges`), each run's inline code balanced (`balanceCode`)
 * and spaced from the run it replaces (`ProseRun.spaced`), keyed by where it starts. A rewrite instead where the diff
 * keeps too little (`isRewrite`), or the passages are too long to compare.
 */
export function proseDiff(before: string, after: string): ProseDiffResult {
  const diffed = wordDiff(before, after)
  if (!diffed || isRewrite(diffed, before, after)) return {kind: 'rewrite', before, after}
  const runs = gatherChanges(diffed)
  const texts = balanceCode(runs)
  const at = {before: 0, after: 0}
  const drawn = runs.map((run, index) => {
    const side = run.op === 'added' ? 'after' : 'before'
    const key = `${run.op}:${at[side]}`
    if (run.op !== 'added') at.before += run.text.length
    if (run.op !== 'removed') at.after += run.text.length
    const replaced = runs[index - 1]
    const spaced = run.op === 'added' && replaced?.op === 'removed' && !endsWithSpace.test(replaced.text) && !startsWithSpace.test(run.text)
    return {key, op: run.op, text: texts[index] ?? '', spaced}
  })
  // A run that was only a tick closing or opening a span (`balanceCode`) has nothing left to draw.
  return {kind: 'runs', runs: drawn.filter(run => run.text !== '')}
}
