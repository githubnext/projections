// The font a data table's cell is set in.
import type {DataTableColumn} from './data-table.js'

/** Whether a column sets a row's cell in the code font (`font`, fixed or chosen per row). */
export const codeCell = <T>(column: DataTableColumn<T>, item: T) =>
  (typeof column.font === 'function' ? column.font(item) : column.font) === 'code'
