// A declaration's name as its row draws it: the button that selects it.
import type {HTMLAttributes} from 'react'
import {identifier} from '@githubnext/projections-renderer-sdk/presentation'
import {BreakableText} from '@githubnext/projections-renderer-kit/react'

/**
 * A declaration's name, the button that selects it: `wraps` onto as many lines as it needs, broken where the kit's
 * `BreakableText` breaks data text (after `.` and `, `, before a camelCase word or an argument list's `(`), else cut
 * to one line with an ellipsis. Either way its whole name is its tooltip.
 */
export function DeclarationName({
  name,
  wraps,
  select,
  onClick,
}: {
  name: string
  wraps: boolean
  /** The SDK's selection attributes (`useSelectControl`). */
  select: HTMLAttributes<HTMLButtonElement>
  onClick: () => void
}) {
  if (wraps) {
    return (
      <button type="button" className="entity-link" {...identifier} title={name} {...select} onClick={onClick}>
        <BreakableText text={name} />
      </button>
    )
  }
  return (
    <button type="button" className="entity-link pk-truncate" {...identifier} title={name} {...select} onClick={onClick}>
      {name}
    </button>
  )
}
