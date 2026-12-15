// How `ValueChange` cuts a value, or a change's two values: to a limit, or whole where a line holds them.
import type {ReactNode} from 'react'
import {cutAtBreak, cutChange} from '../cut.js'
import {textSegments} from '../wrap.js'
import {changeLead, valueChangeLimit} from '../constants/react.js'

/**
 * A value as `ValueChange` shows it: a string over `limit` characters cut at a word or identifier boundary
 * (`cutAtBreak`), with the whole string for its tooltip; anything else as it is.
 */
export function cut(value: ReactNode, limit: number | false): {shown: ReactNode; whole?: string; excerpt?: true} {
  if (typeof value !== 'string' || limit === false) return {shown: value}
  const shown = cutAtBreak(value, limit)
  return shown === value ? {shown} : {shown, whole: value}
}

export type Cut = ReturnType<typeof cut>

/** Where the word (`textSegments`, trimmed) of `text` that holds the character at `index` starts, and the word. */
function wordAt(text: string, index: number): {start: number; word: string} | undefined {
  let start = 0
  for (const segment of textSegments(text)) {
    if (index < start + segment.length) return {start: start + segment.length - segment.trimStart().length, word: segment.trim()}
    start += segment.length
  }
  return undefined
}

/**
 * Whether `text` changes at `at` inside a word longer than `valueChangeLimit`, further in than `changeLead` characters:
 * `BreakableText` sets such a word whole and cuts it at its line's end, so a narrow line would cut the text before the
 * change. A change at a word's end (the space after it, an appended word) is not inside it.
 */
export function hidesAt(text: string, at: number): boolean {
  const found = wordAt(text, at)
  return (
    found !== undefined && found.word.length > valueChangeLimit && at - found.start > changeLead && at < found.start + found.word.length
  )
}

/** `text` from `changeLead` characters before `at`, where it changes (`hidesAt`): an excerpt, whole in its tooltip. */
export function excerptFrom(text: string, at: number): Cut {
  return {shown: `…${text.slice(at - changeLead)}`, whole: text, excerpt: true}
}

/**
 * A change's two values shown whole (`ValueChange` with no `limit`), unless they first differ inside a word longer than
 * `valueChangeLimit` (`hidesAt`), which a narrow line would cut before the difference, so the two would read alike. Then
 * each is an excerpt from `changeLead` characters before it (`excerptFrom`), which shows it at any width; the
 * wrap-before-cut check passes an excerpt by (`excerptMark`). A shorter word shows whole, as it did under the old default.
 */
export function wholeChange(before: ReactNode, after: ReactNode): [Cut, Cut] {
  if (typeof before !== 'string' || typeof after !== 'string') return [{shown: before}, {shown: after}]
  const same = sharedStart(before, after)
  if (!hidesAt(before, same) && !hidesAt(after, same)) return [{shown: before}, {shown: after}]
  return [excerptFrom(before, same), excerptFrom(after, same)]
}

/**
 * A change's two values as `ValueChange` shows them: two strings over `limit` cut together, from the word where they
 * first differ when what they share would hide it (`cutChange`); anything else each as `cut` cuts it. A side that
 * starts past what the two share is an excerpt (`excerpt`), as a diff card's excerpt of a long change is.
 */
export function cutBoth(before: ReactNode, after: ReactNode, limit: number | false): [Cut, Cut] {
  if (typeof before !== 'string' || typeof after !== 'string' || limit === false) return [cut(before, limit), cut(after, limit)]
  const [was, now] = cutChange(before, after, limit)
  const side = (shown: string, whole: string): Cut => {
    if (shown === whole) return {shown}
    return shown.startsWith('…') && !whole.startsWith('…') ? {shown, whole, excerpt: true} : {shown, whole}
  }
  return [side(was, before), side(now, after)]
}

/** How many characters two texts share at their start. */
export function sharedStart(a: string, b: string): number {
  let at = 0
  while (at < a.length && at < b.length && a.charAt(at) === b.charAt(at)) at++
  return at
}
