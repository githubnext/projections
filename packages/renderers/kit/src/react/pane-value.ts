// What a held pane shows of a change's two values (`ValueChange`, `ValueText`).
import type {ReactNode} from 'react'
import type {ChangeClassification, Pane} from '../emphasis.js'
import {presenceStatus} from '../policy/presence.js'

export const present = (value: ReactNode) => value !== undefined && value !== null && value !== false

/**
 * A value change as a held pane shows it: only its side's value, in its change's hue (modified when both sides have
 * one, else removed in Before or added in After), or nothing when its side has none.
 */
export function paneValue(before: ReactNode, after: ReactNode, pane: Pane): {value: ReactNode; change: ChangeClassification} | undefined {
  const value = pane === 'before' ? before : after
  if (!present(value)) return undefined
  return {value, change: presenceStatus(present(before), present(after), true)}
}
