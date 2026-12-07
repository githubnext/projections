// Parts of a data table's cell outside the diff: a version as a pill, and the versions it reserves room for.
import type {ReactNode} from 'react'
import {identifier as identifierAttributes} from '@githubnext/projections-renderer-sdk/presentation'

/**
 * A version as a pill in its side's hue while its change is emphasized, in its own font; as `room`, the same box
 * unmarked, which a cell reserves unseen.
 */
export function ValuePill({
  at,
  code,
  room = false,
  children,
}: {
  at: 'before' | 'after'
  code: boolean
  room?: boolean
  children: ReactNode
}) {
  const label = (
    <span className="pk-label" {...(code ? identifierAttributes : {})}>
      {children}
    </span>
  )
  if (room) return <span className="pk-table-value pk-table-value-room">{label}</span>
  return (
    <span className="pk-change-pill pk-table-value" data-change={at === 'before' ? 'removed' : 'added'}>
      <span className="sr-only">{at === 'before' ? 'was ' : 'now '}</span>
      {label}
    </span>
  )
}

/**
 * The version shown over the other, unseen, so the column keeps one width for the whole transition and nothing moves
 * when the value switches; and, for a changed cell, both versions as pills (`pills`), unseen, so marking it moves
 * nothing either.
 */
export function CellReserve({
  shown,
  other,
  otherCode,
  pills,
}: {
  shown: ReactNode
  other: ReactNode
  otherCode: boolean
  pills?: readonly [ReactNode, ReactNode] | undefined
}) {
  return (
    <span className="pk-table-reserve">
      {shown}
      <span className="pk-table-reserve-other" aria-hidden="true" {...(otherCode ? identifierAttributes : {})}>
        {other}
      </span>
      {pills && (
        <span className="pk-table-reserve-other" aria-hidden="true">
          {pills[0]}
        </span>
      )}
      {pills && (
        <span className="pk-table-reserve-other" aria-hidden="true">
          {pills[1]}
        </span>
      )}
    </span>
  )
}
