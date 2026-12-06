// The parts of `ValueChange`: a value cut to its limit, and a list's change as the members it gained and lost.
import type {ReactNode} from 'react'
import {changedValue, identifier as identifierAttributes} from '@githubnext/projections-renderer-sdk/presentation'
import type {ListMembers} from '../diff/lines.js'
import {cutAtBreak, cutChange} from '../cut.js'

/**
 * A value as `ValueChange` shows it: a string over `limit` characters cut at a word or identifier boundary
 * (`cutAtBreak`), with the whole string for its tooltip; anything else as it is.
 */
export function cut(value: ReactNode, limit: number | false): {shown: ReactNode; whole?: string} {
  if (typeof value !== 'string' || limit === false) return {shown: value}
  const shown = cutAtBreak(value, limit)
  return shown === value ? {shown} : {shown, whole: value}
}

type Cut = ReturnType<typeof cut>

/**
 * A change's two values as `ValueChange` shows them: two strings over `limit` cut together, from the word where they
 * first differ when what they share would hide it (`cutChange`); anything else each as `cut` cuts it.
 */
export function cutBoth(before: ReactNode, after: ReactNode, limit: number | false): [Cut, Cut] {
  if (typeof before !== 'string' || typeof after !== 'string' || limit === false) return [cut(before, limit), cut(after, limit)]
  const [was, now] = cutChange(before, after, limit)
  return [was === before ? {shown: was} : {shown: was, whole: before}, now === after ? {shown: now} : {shown: now, whole: after}]
}

export type Scalar = string | number | boolean | null
export const scalarList = (value: unknown): value is readonly Scalar[] =>
  Array.isArray(value) &&
  value.every(item => item === null || typeof item === 'string' || typeof item === 'number' || typeof item === 'boolean')

/**
 * Each member's text cut to `limit` as `cut` cuts it, except members whose cuts would read alike though they differ (a
 * long name changed only at its end): those are cut together, each from where it first differs from the first of them
 * (`cutChange`).
 */
function memberCuts(texts: readonly string[], limit: number | false): Map<string, Cut> {
  const cuts = new Map(texts.map(text => [text, cut(text, limit)]))
  if (limit === false) return cuts
  const alike = new Map<string, string[]>()
  for (const text of new Set(texts)) {
    const key = cutAtBreak(text, limit)
    alike.set(key, [...(alike.get(key) ?? []), text])
  }
  for (const group of alike.values()) {
    const [first, ...others] = group
    if (first === undefined || others.length === 0) continue
    const whole = (text: string, shown: string): Cut => (shown === text ? {shown} : {shown, whole: text})
    cuts.set(first, whole(first, cutChange(first, others[0] ?? first, limit)[0]))
    for (const other of others) cuts.set(other, whole(other, cutChange(first, other, limit)[1]))
  }
  return cuts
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
    const {shown, whole} = cuts.get(text) ?? cut(text, limit)
    return (
      <Tag key={key} className={pill ? 'pk-change-pill' : 'pk-value-mark'} data-change={change} {...changedValue} title={whole}>
        <span className="sr-only">{change === 'removed' ? 'removed ' : 'added '}</span>
        {!pill && (
          <span className="pk-value-sign" aria-hidden="true">
            {change === 'removed' ? '−' : '+'}
          </span>
        )}
        <span className={pill ? 'pk-label' : undefined} {...label}>
          {shown}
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
