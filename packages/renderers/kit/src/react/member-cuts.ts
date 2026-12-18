// How a list's change cuts its members' texts (`MemberChange`): to a limit, or whole where a line holds them.
import {changeLead, valueChangeLimit} from '../constants/react.js'
import {textSegments} from '../wrap.js'
import {cut, cutBoth, excerptFrom, hidesAt, sharedStart, type Cut} from './value-cuts.js'

/** How a cut reads: its shown text, or, as `drawn`, what a line shows of it first (`valueChangeLimit` characters). */
function reading(side: Cut | undefined, drawn: boolean): unknown {
  const shown = side?.shown
  return drawn && typeof shown === 'string' ? shown.slice(0, valueChangeLimit) : shown
}

/** Texts grouped by how they read once cut: alike whole, or alike as a line starts to draw them (`drawn`). */
function byCut(texts: Iterable<string>, cuts: ReadonlyMap<string, Cut>, drawn = false): string[][] {
  const groups = new Map<unknown, string[]>()
  for (const text of texts) {
    const key = reading(cuts.get(text), drawn)
    groups.set(key, [...(groups.get(key) ?? []), text])
  }
  return [...groups.values()]
}

/**
 * Each member's text cut to `limit` as `cut` cuts it, except members whose cuts would read alike though they differ (a
 * long name changed only at its end): each of those is cut against the one it shares the longest start with
 * (`cutBoth`), so it shows where it differs from it, an excerpt where it starts past what they share; any that still
 * read alike are shown whole. With no limit, each is whole unless a narrow line could hide where it differs from another
 * (`wholeMembers`).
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
 * Members shown whole (no `limit`), except one that changes, from any other member, inside a word longer than
 * `valueChangeLimit` (`hidesAt`): an excerpt from just before the furthest such change (`excerptFrom`). Excerpts a line
 * would start drawing alike (`namea…1` and `nameb…1` both `…qqqq1`) keep the start that tells them apart (`telling`);
 * any still alike keep their excerpts, which show the change. A list with no such word is shown whole as it is.
 */
function wholeMembers(texts: readonly string[], cuts: Map<string, Cut>): Map<string, Cut> {
  const distinct = [...new Set(texts)]
  const long = distinct.filter(holdsLongWord)
  // Each text with a long word against every other member: one may differ from it inside that word, another after it.
  for (const text of long) {
    // Each offset once: many members may share a start with this one, and only the furthest that hides a change counts.
    const offsets = new Set(distinct.flatMap(other => (other === text ? [] : [sharedStart(text, other)])))
    const hidden = [...offsets].filter(at => hidesAt(text, at))
    if (hidden.length) cuts.set(text, excerptFrom(text, Math.max(...hidden)))
  }
  for (const group of alike(cuts, true)) for (const text of group) cuts.set(text, telling(text, group, cuts.get(text)))
  // Members still alike show whole, except excerpts: shown whole, a long word hides their change; an excerpt shows it.
  for (const group of alike(cuts)) for (const text of group) if (!cuts.get(text)?.excerpt) cuts.set(text, {shown: text})
  return cuts
}

/** The member of `group` other than `text` that shares the longest start with it, if there is one. */
function nearestOf(text: string, group: readonly string[]): string | undefined {
  const others = group.filter(other => other !== text)
  return others.length ? others.reduce((best, other) => (sharedStart(text, other) > sharedStart(text, best) ? other : best)) : undefined
}

/** Groups of two or more members whose cuts read alike: whole, or as a line starts to draw them (`drawn`). */
function alike(cuts: ReadonlyMap<string, Cut>, drawn = false): string[][] {
  return byCut(cuts.keys(), cuts, drawn).filter(group => group.length > 1)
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
