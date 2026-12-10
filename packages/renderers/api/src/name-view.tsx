// A declaration's name as its row draws it: the button that selects it.
import type {HTMLAttributes} from 'react'
import {identifier} from '@githubnext/projections-renderer-sdk/presentation'
import {BreakableText} from '@githubnext/projections-renderer-kit/react'

/**
 * A compact row's name cut to one line on purpose, to keep a one-line row one line (`name-fit.ts`): marked so the
 * renderer checks' `wrap-before-cut` takes it as a density cut, with its whole name as its title.
 */
const densityCut = (whole: string) => ({'data-projections-cut': 'density', title: whole})

/**
 * A declaration's name, the button that selects it: its compact row's `qualified` name, else its `label`. It `wraps`
 * onto as many lines as it needs, broken where the kit's `BreakableText` breaks data text (after `.` and `, `, before
 * a camelCase word or an argument list's `(`); else it is one line, cut with an ellipsis. Its whole name is its
 * tooltip.
 */
export function DeclarationName({
  label,
  qualified,
  wraps,
  select,
  onClick,
}: {
  label: string
  qualified: string | undefined
  wraps: boolean
  /** The SDK's selection attributes (`useSelectControl`). */
  select: HTMLAttributes<HTMLButtonElement>
  onClick: () => void
}) {
  const name = qualified ?? label
  if (wraps) {
    return (
      <button type="button" className="entity-link" {...identifier} title={name} {...select} onClick={onClick}>
        <BreakableText text={name} />
      </button>
    )
  }
  const cut = qualified === undefined ? {title: name} : densityCut(name)
  return (
    <button type="button" className="entity-link pk-truncate" {...identifier} {...cut} {...select} onClick={onClick}>
      {name}
    </button>
  )
}
