// The parts of `ValueChange`: a value cut to its limit, and a list's change as the members it gained and lost.
import type {ReactNode} from 'react'
import {changedValue, identifier as identifierAttributes} from '@githubnext/projections-renderer-sdk/presentation'
import {listSigns, type ListMembers} from '../diff/lines.js'
import {cutAtBreak, cutChange, excerptAttribute} from '../cut.js'
import {breakable} from './breakable.js'
import {textSegments} from '../wrap.js'
import {changeLead, valueChangeLimit} from '../constants.js'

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

/** Where the segment (`textSegments`) of `text` that holds the character at `index` starts, and the segment, trimmed. */
function segmentAt(text: string, index: number): {start: number; word: string} | undefined {
  let start = 0
  for (const segment of textSegments(text)) {
    if (index < start + segment.length) return {start, word: segment.trim()}
    start += segment.length
  }
  return undefined
}

/**
 * A change's two values shown whole (`ValueChange` with no `limit`), unless they first differ, further in than
 * `changeLead` characters, inside a word longer than `valueChangeLimit` (the length a value was cut at by default):
 * `BreakableText` sets such a word whole and cuts it at its line's end, so a narrow line would cut both before the
 * difference, and they would read alike. Then each is an excerpt from `changeLead` characters before it, which shows it
 * at any width, the whole value in its tooltip; the wrap-before-cut check passes an excerpt by (`excerptMark`). A
 * shorter word shows whole, as it did under the old default.
 */
export function wholeChange(before: ReactNode, after: ReactNode): [Cut, Cut] {
  if (typeof before !== 'string' || typeof after !== 'string') return [{shown: before}, {shown: after}]
  const same = sharedStart(before, after)
  const hides = [before, after].some(text => {
    const found = segmentAt(text, same)
    return found !== undefined && found.word.length > valueChangeLimit && same - found.start > changeLead
  })
  if (!hides) return [{shown: before}, {shown: after}]
  const from = same - changeLead
  const excerpt = (text: string): Cut => ({shown: `…${text.slice(from)}`, whole: text, excerpt: true})
  return [excerpt(before), excerpt(after)]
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

/**
 * The mark of a side that is an excerpt (`cutBoth`): its ellipsis stands for the start both sides share, left out to
 * show where they differ, which the `wrap-before-cut` check passes by (`excerptAttribute`) as it does a diff card's.
 */
export function excerptMark(side: Cut): {[excerptAttribute]?: ''} {
  return side.excerpt ? {[excerptAttribute]: ''} : {}
}

export type Scalar = string | number | boolean | null
export const scalarList = (value: unknown): value is readonly Scalar[] =>
  Array.isArray(value) &&
  value.every(item => item === null || typeof item === 'string' || typeof item === 'number' || typeof item === 'boolean')

/** How many characters two texts share at their start. */
function sharedStart(a: string, b: string): number {
  let at = 0
  while (at < a.length && at < b.length && a.charAt(at) === b.charAt(at)) at++
  return at
}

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
function memberCuts(texts: readonly string[], limit: number | false): Map<string, Cut> {
  const cuts = new Map(texts.map(text => [text, cut(text, limit)]))
  // With a limit, only members whose cuts read alike are cut again; with none, every member may hide where it differs.
  const against = limit === false ? [texts] : byCut(new Set(texts), cuts).filter(group => group.length > 1)
  for (const group of against) {
    for (const text of group) {
      const nearest = nearestOf(text, group)
      if (nearest === undefined) continue
      cuts.set(text, limit === false ? wholeChange(nearest, text)[1] : cutBoth(nearest, text, limit)[1])
    }
  }
  // Members that differ at their start can share the end an excerpt shows (`a…1` and `b…1` both `…qqqq1`): each of
  // those keeps its first `changeLead` characters before the excerpt, so the start that tells them apart shows too.
  for (const group of alike(cuts)) for (const text of group) cuts.set(text, withStart(text, cuts.get(text)))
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

/** An excerpt with its text's first `changeLead` characters before it; any other cut as it is. */
function withStart(text: string, side: Cut | undefined): Cut {
  if (!side?.excerpt || typeof side.shown !== 'string') return side ?? {shown: text}
  return {...side, shown: `${text.slice(0, changeLead)}${side.shown}`}
}

/** A list's change as the members it gained and lost: each removed one struck through, then each added one. */
export function MemberChange({
  members,
  variant,
  code,
  limit,
  className,
}: {
  members: ListMembers
  variant: 'pills' | 'text'
  code: boolean
  limit: number | false
  className?: string | undefined
}) {
  const label = code ? identifierAttributes : {}
  const pill = variant === 'pills'
  const cuts = memberCuts([...members.removed, ...members.added], limit)
  const member = (text: string, change: 'added' | 'removed', key: string) => {
    const Tag = change === 'removed' ? 'del' : 'ins'
    const side = cuts.get(text) ?? cut(text, limit)
    const {shown, whole} = side
    return (
      <Tag
        key={key}
        className={pill ? 'pk-change-pill' : 'pk-value-mark'}
        data-change={change}
        {...changedValue}
        title={whole}
        {...excerptMark(side)}
      >
        <span className="sr-only">{change === 'removed' ? 'removed ' : 'added '}</span>
        {!pill && (
          <span className="pk-value-sign" aria-hidden="true">
            {listSigns[change]}
          </span>
        )}
        <span className={pill ? 'pk-label' : undefined} {...label}>
          {/* Broken only between its words, as every value is (paperless-ngx trial F-ada7b9547114). */}
          {breakable(shown, {title: whole})}
        </span>
      </Tag>
    )
  }
  return (
    <span className={`pk-value-change${className ? ` ${className}` : ''}`} data-members="" {...(pill ? {} : {'data-variant': 'text'})}>
      {members.removed.map((text, index) => member(text, 'removed', `removed-${index}`))}
      {members.added.map((text, index) => member(text, 'added', `added-${index}`))}
    </span>
  )
}

/**
 * An item a list gained or lost, marked where it stands in its list (`listChange`): in its change's hue, struck through
 * when removed, with its sign (`+`, `−`) so the change never rests on hue alone. `sign` false continues an item a line
 * break split, whose sign its first part showed.
 */
export function ListChangeMark({change, sign = true, children}: {change: 'added' | 'removed'; sign?: boolean; children: ReactNode}) {
  const Tag = change === 'removed' ? 'del' : 'ins'
  return (
    <Tag className="pk-value-mark" data-change={change} {...changedValue}>
      {sign && (
        <>
          <span className="sr-only">{change === 'removed' ? 'removed ' : 'added '}</span>
          <span className="pk-value-sign" aria-hidden="true">
            {listSigns[change]}
          </span>
        </>
      )}
      {children}
    </Tag>
  )
}
