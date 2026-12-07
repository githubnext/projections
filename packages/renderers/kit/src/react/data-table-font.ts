// The font a data table's cell is set in.
import type {ReactNode} from 'react'
import {breakable} from './breakable.js'
import type {DataTableColumn} from './data-table.js'

/** Whether a column sets a row's cell in the code font (`font`, fixed or chosen per row). */
export const codeCell = <T>(column: DataTableColumn<T>, item: T) =>
  (typeof column.font === 'function' ? column.font(item) : column.font) === 'code'

/**
 * A cell's text as it wraps in its column: between words and identifier segments (`BreakableText`), as a changed
 * value's is, so a long identifier wraps rather than widening its column past its limit. Numbers stay whole.
 */
export const wrapping = <T>(column: DataTableColumn<T>, content: ReactNode): ReactNode =>
  column.sort === 'number' ? content : breakable(content)
