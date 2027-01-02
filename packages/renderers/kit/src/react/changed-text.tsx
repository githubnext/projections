// Text inside a changed value, which the kit never cuts where it could break: what a cut hides may be what changed.
import {createContext, use, type ReactNode} from 'react'
import {changedValueAttribute} from '@githubnext/projections-renderer-sdk/presentation'

const InChangedValue = createContext(false)

/**
 * Whether the text being drawn is part of a changed value (`ChangedValueScope`): its long words then break where their
 * line ends rather than being cut (`BreakableText`).
 */
export function useInChangedValue(): boolean {
  return use(InChangedValue)
}

/**
 * What it holds is part of a changed value (`marked`, the default), as the element it draws in marks it
 * (`data-projections-changed-value`): `BreakableText` in it breaks a long word where its line ends rather than cutting
 * it, which the `wrap-before-cut` check holds a changed value to. Unmarked, it changes nothing.
 */
export function ChangedValueScope({marked = true, children}: {marked?: boolean; children: ReactNode}) {
  // Always the provider, so a mark that comes or goes keeps what it holds mounted (its focus and state).
  const inherited = use(InChangedValue)
  return <InChangedValue value={marked || inherited}>{children}</InChangedValue>
}

/** Whether attributes mark their element as a changed value (`changedValue`, `memberMark`, `cardMemberMark`). */
export function marksChangedValue(attributes: object): boolean {
  return changedValueAttribute in attributes
}
