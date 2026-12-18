// Keeps a data table's `width: 'equal'` columns as wide as each other however narrow its frame.
import {useLayoutEffect, type RefObject} from 'react'
import {equalMinimum} from './data-table-tracks.js'
import {equalWidthSlack} from '../constants/react.js'

/**
 * Keeps the columns at `indexes` of the grid `table` (its `width: 'equal'` columns, `equalColumns`) one width. Where the
 * frame has room, the grid's flexible tracks are already equal. Where it is too narrow, grid gives each its own
 * content's least width, so they come out uneven: the widest of them is then set as the least width of all of them
 * (`equalMinimum`), and the table scrolls sideways rather than make them uneven. Measured as the table lays out, again
 * whenever it resizes, and whenever what it draws (`content`) changes.
 */
export function useEqualColumns(table: RefObject<HTMLElement | null>, indexes: readonly number[], content: unknown): void {
  const key = indexes.join(',')
  useLayoutEffect(() => {
    const element = table.current
    if (!element || key === '') return undefined
    const shared = key.split(',').map(Number)
    const measure = () => {
      element.style.removeProperty(equalMinimum)
      const tracks = getComputedStyle(element)
        .gridTemplateColumns.split(' ')
        .map(track => Number.parseFloat(track))
      const widths = shared.map(index => tracks[index] ?? 0)
      const widest = Math.max(...widths)
      if (widest - Math.min(...widths) > equalWidthSlack) element.style.setProperty(equalMinimum, `${widest}px`)
    }
    measure()
    const observer = new ResizeObserver(measure)
    observer.observe(element)
    return () => {
      observer.disconnect()
      element.style.removeProperty(equalMinimum)
    }
  }, [table, key, content])
}
