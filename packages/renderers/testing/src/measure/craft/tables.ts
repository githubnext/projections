// Tables whose cells repeat both their headings (probe call `craft`).
import {describe} from '../paint.js'
import {shown, textOf} from './shared.js'

const cellSelector = 'td, th, [role="cell"], [role="gridcell"], [role="columnheader"], [role="rowheader"]'
const cellsOf = (row: Element) => [...row.children].filter(cell => cell.matches(cellSelector))
const spans = (cell: Element) => cell instanceof HTMLTableCellElement && (cell.colSpan > 1 || cell.rowSpan > 1)

/** How many of a row's data cells are shown (empty or not), and how many repeat both their row's and column's heading. */
function rowRepeats(row: Element, columns: readonly string[]): {cells: number; repeated: number; example: string} {
  const result = {cells: 0, repeated: 0, example: ''}
  const cells = cellsOf(row)
  const heading = cells.find(cell => cell.matches('th, [role="rowheader"]'))
  if (!heading) return result
  const rowText = textOf(heading)
  for (const [index, cell] of cells.entries()) {
    if (cell === heading || !shown(cell)) continue
    result.cells += 1
    // A heading shorter than two characters ("#", "%") is in too many texts to say a cell repeats it.
    const column = columns[index] ?? ''
    if (rowText.length < 2 || column.length < 2) continue
    const text = textOf(cell)
    if (text.includes(rowText) && text.includes(column)) {
      result.repeated += 1
      result.example ||= text
    }
  }
  return result
}

/**
 * Tables in a unit (or the document) whose cells mostly repeat both their row's and their column's heading in the text
 * they show: a cell under "TransparentCompiler" beside "windows-latest" reading "windows-latest · TransparentCompiler"
 * says nothing its headings don't.
 */
export function repeatedHeadings(root: Element): {table: string; repeated: number; cells: number; example: string}[] {
  const found: {table: string; repeated: number; cells: number; example: string}[] = []
  for (const table of root.querySelectorAll('table, [role="grid"], [role="table"]')) {
    if (!shown(table)) continue
    const rows = [...table.querySelectorAll('tr, [role="row"]')].filter(
      row => row.closest('table, [role="grid"], [role="table"]') === table,
    )
    if (rows.some(row => cellsOf(row).some(spans))) continue
    const header = rows.find(row => cellsOf(row).every(cell => cell.matches('th, [role="columnheader"]')))
    if (!header) continue
    const columns = cellsOf(header).map(textOf)
    const totals = rows
      .filter(row => row !== header)
      .map(row => rowRepeats(row, columns))
      .reduce((sum, row) => ({cells: sum.cells + row.cells, repeated: sum.repeated + row.repeated, example: sum.example || row.example}), {
        cells: 0,
        repeated: 0,
        example: '',
      })
    if (totals.cells >= 2 && totals.repeated * 2 > totals.cells) found.push({table: describe(table), ...totals})
  }
  return found
}
