// Where a wrapping summary bar's rows of figures start, so no separator leads a row.
import {useEffect, useLayoutEffect, useState, type RefObject} from 'react'
import {summaryRowTolerance} from '../constants.js'

/** The row starts measured for one content `key` and one `layout` (a count of width changes and font loads). */
interface Measured {
  key: string
  layout: number
  starts: ReadonlySet<number>
}

/**
 * Before a figure that starts a row of a wrapping bar (`useSummaryRowStarts`): an empty row of its own, so the figure
 * stays at its row's start without the separator it drops there.
 */
export const RowBreak = () => <li aria-hidden="true" data-summary-break="" className="pj:h-0 pj:basis-full" />

/** No figure starts a row but the first. */
const none: ReadonlySet<number> = new Set()

/**
 * The indexes, among `list`'s figures (`[data-summary-figure]` children), of those after the first that start a row:
 * each lies wholly below the figure before it, which a figure on the same row, centred with it, never does.
 */
function measureRowStarts(list: HTMLElement): ReadonlySet<number> {
  const boxes = [...list.children].filter(child => child.matches('[data-summary-figure]')).map(child => child.getBoundingClientRect())
  const starts = new Set<number>()
  boxes.forEach((box, index) => {
    const before = boxes[index - 1]
    if (before && box.top >= before.bottom - summaryRowTolerance) starts.add(index)
  })
  return starts
}

/**
 * The figures (by index in `list`, the bar's `ph-summary-figures`) that start a row of a wrapping summary bar, after
 * the first, so `SummaryBar` drops their separators: a separator goes between two figures on a row, never before a
 * row's first. They are measured as the figures wrap with every separator in place, then each starts its row after a
 * break (`RowBreak`), so taking its separator away, which leaves its row more room, moves no figure up a row. Measured
 * again whenever `key` (the figures' words) changes, `room` (the element whose width the bar takes: `bar`'s own when
 * it isn't as wide as its content) changes width, or fonts load. None when not `active` (a bar that never wraps).
 */
export function useSummaryRowStarts(
  list: RefObject<HTMLElement | null>,
  room: RefObject<HTMLElement | null>,
  active: boolean,
  key: string,
): ReadonlySet<number> {
  const [measured, setMeasured] = useState<Measured>()
  const [layout, setLayout] = useState(0)
  const current = active && measured?.key === key && measured.layout === layout
  // Until measured for these words and this width, the figures wrap with every separator and no break, as measured.
  useLayoutEffect(() => {
    const element = list.current
    if (!active || current || !element) return
    // eslint-disable-next-line react-hooks/set-state-in-effect -- the figures' own layout is the input, read before paint
    setMeasured({key, layout, starts: measureRowStarts(element)})
  }, [active, current, key, layout, list])
  // Passive, so a `room` an ancestor holds is attached (its ref is set after this layout effect, on mount).
  useEffect(() => {
    const element = room.current
    if (!active || !element) return undefined
    // Unknown until its first notice, which measures again: the width may have changed since the figures were measured.
    let width: number | undefined
    const observer = new ResizeObserver(() => {
      const next = element.getBoundingClientRect().width
      if (next === width) return
      width = next
      setLayout(count => count + 1)
    })
    observer.observe(element)
    const fonts = element.ownerDocument.fonts as FontFaceSet | undefined
    const loaded = () => setLayout(count => count + 1)
    fonts?.addEventListener('loadingdone', loaded)
    return () => {
      observer.disconnect()
      fonts?.removeEventListener('loadingdone', loaded)
      // Unobserved, the width may change unseen: wrapping again, the figures are measured again.
      setLayout(count => count + 1)
    }
  }, [active, room])
  return current ? measured.starts : none
}
