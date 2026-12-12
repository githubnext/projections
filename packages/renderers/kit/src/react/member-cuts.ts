// How a list's change cuts its members' texts (`MemberChange`): to a limit, or whole where a line holds them.
import {changeLead, valueChangeLimit} from '../constants.js'
import {textSegments} from '../wrap.js'
import {cut, cutBoth, sharedStart, wholeChange, type Cut} from './value-cuts.js'

/** Texts grouped by how they read once cut. */
function byCut(texts: Iterable<string>, cuts: ReadonlyMap<string, Cut>): string[][] {
  const groups = new Map<unknown, string[]>()
  for (const text of texts) {
    const key = cuts.get(text)?.shown
    groups.set(key, [...(groups.get(key) ?? []), text])
  }
  return [...groups.values()]
}

/**
 * Each member's text cut to `limit` as `cut` cuts it, except members whose cuts would read alike though they differ (a
 * long name changed only at its end): each of those is cut against the one it shares the longest start with
 * (`cutBoth`), so it shows where it differs from it, an excerpt where it starts past what they share; any that still
 * read alike are shown whole. With no limit, each is whole unless a narrow line could hide where it differs from that
 * one (`wholeChange`).
 */
export function memberCuts(texts: readonly string[], limit: number | false): Map<string, Cut> {
  const cuts = new Map(texts.map(text => [text, cut(text, limit)]))
  if (limit === false) return wholeMembers(texts, cuts)
  for (const group of alike(cuts)) {
    for (const text of group) {
      const nearest = nearestOf(text, group)
      if (nearest !== undefined) cuts.set(text, cutBoth(nearest, text, limit)[1])
    }
  }
  for (const group of alike(cuts)) for (const text of group) cuts.set(text, {shown: text})
  return cuts
}

/** Whether a text holds a word longer than `valueChangeLimit`, which a line can't hold whole. */
const holdsLongWord = (text: string) => textSegments(text).some(segment => segment.trim().length > valueChangeLimit)

/**
 * Members shown whole (no `limit`), except one that differs, inside a word longer than `valueChangeLimit`, from the one it
 * shares the longest start with, a neighbour in sorted order: an excerpt from just before the difference
 * (`wholeChange`). Members whose excerpts read alike (`namea…1` and `nameb…1` both `…qqqq1`) keep the start that tells
 * them apart (`telling`); any still alike show whole. A list with no such word is shown whole as it is.
 */
function wholeMembers(texts: readonly string[], cuts: Map<string, Cut>): Map<string, Cut> {
  if (!texts.some(holdsLongWord)) return cuts
  // Each text once: a repeated member's nearest is another text, never itself.
  const sorted = [...new Set(texts)].toSorted()
  sorted.forEach((text, index) => {
    const [previous, next] = [sorted[index - 1], sorted[index + 1]]
    const nearest = sharedStart(text, previous ?? '') >= sharedStart(text, next ?? '') ? previous : next
    if (nearest !== undefined) cuts.set(text, wholeChange(nearest, text)[1])
  })
  for (const group of alike(cuts)) for (const text of group) cuts.set(text, telling(text, group, cuts.get(text)))
  for (const group of alike(cuts)) for (const text of group) cuts.set(text, {shown: text})
  return cuts
}

/** The member of `group` other than `text` that shares the longest start with it, if there is one. */
function nearestOf(text: string, group: readonly string[]): string | undefined {
  const others = group.filter(other => other !== text)
  return others.length ? others.reduce((best, other) => (sharedStart(text, other) > sharedStart(text, best) ? other : best)) : undefined
}

/** Groups of two or more members whose cuts read alike. */
function alike(cuts: ReadonlyMap<string, Cut>): string[][] {
  return byCut(cuts.keys(), cuts).filter(group => group.length > 1)
}

/**
 * An excerpt with the start that tells its text apart from the others in `group` before it: up to the character where it
 * first differs from the one most like it, that character's `changeLead` before it (`…`-cut past its first ones) where
 * that is further in, so it stays short; any other cut as it is.
 */
function telling(text: string, group: readonly string[], side: Cut | undefined): Cut {
  if (!side?.excerpt || typeof side.shown !== 'string') return side ?? {shown: text}
  const differs = Math.max(...group.filter(other => other !== text).map(other => sharedStart(text, other)))
  const start =
    differs <= changeLead ? text.slice(0, differs + 1) : `${text.slice(0, changeLead)}…${text.slice(differs - changeLead, differs + 1)}`
  return {...side, shown: `${start}${side.shown}`}
}
