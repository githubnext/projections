// The parts of `ValueChange`: a value cut to its limit, and a list's change as the members it gained and lost.
import type {ReactNode} from 'react'
import {changedValue, identifier as identifierAttributes} from '@githubnext/projections-renderer-sdk/presentation'
import {listSigns, type ListMembers} from '../diff/lines.js'
import {excerptAttribute} from '../cut.js'
import {breakable} from './breakable.js'
import {memberCuts} from './member-cuts.js'
import {cut, type Cut} from './value-cuts.js'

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
