// The stage's measurements: the size each card draws at, and the room kept clear of what the host lays over it.
import {useLayoutEffect, useMemo, useState, type CSSProperties, type RefObject} from 'react'
import {useStageCover, useStageInsetBottom, useStageInsetTop} from '@githubnext/projections-renderer-kit/react'
import {stagePadding} from './constants.js'

/** Inline styles that may set custom properties (`--emphasis`). */
export type Style = CSSProperties & Record<`--${string}`, number | string>

export interface Size {
  width: number
  height: number
}

const same = (a: ReadonlyMap<string, Size> | undefined, b: ReadonlyMap<string, Size>) =>
  a?.size === b.size && [...b].every(([id, size]) => a.get(id)?.width === size.width && a.get(id)?.height === size.height)

/**
 * Each card's size as drawn, by row ID (`data-gha-node`), of the cards `ids` names (the scope asked for, not the old
 * scope's cards still drawn while it is laid out), read again whenever a card resizes (fonts, content) or `ids` changes.
 * A card whose note on the needs left out moves with a scope switch is read from its copy drawn as the scope asked for
 * draws it (`data-gha-measure-for`, `ScopeMeasure`), so the layout never follows the note's room.
 */
export function useCardSizes(container: RefObject<HTMLElement | null>, ids: ReadonlySet<string>): Map<string, Size> | undefined {
  const [sizes, setSizes] = useState<Map<string, Size>>()
  useLayoutEffect(() => {
    const element = container.current
    if (!element) return undefined
    const read = () => {
      const next = new Map<string, Size>()
      // A card whose note moves with a scope switch is read from its copy as the scope asked for draws it (`ScopeMeasure`).
      const copies = element.closest('.gha-view')?.querySelector('[data-gha-scope-measure]')
      const unread = new Set<string>()
      for (const node of element.querySelectorAll<HTMLElement>('[data-gha-node]')) {
        const id = node.dataset.ghaNode
        if (id === undefined || !ids.has(id)) continue
        const copy = node.querySelector('[data-gha-needs-room]')
          ? copies?.querySelector<HTMLElement>(`[data-gha-measure-for="${CSS.escape(id)}"]`)
          : node
        if (copy) next.set(id, {width: Math.ceil(copy.offsetWidth), height: Math.ceil(copy.offsetHeight)})
        else unread.add(id)
      }
      // One whose copy isn't drawn yet keeps the size read before.
      setSizes(previous => {
        for (const id of unread) {
          const kept = previous?.get(id)
          if (kept) next.set(id, kept)
        }
        return same(previous, next) ? previous : next
      })
    }
    read()
    const observer = new ResizeObserver(read)
    for (const node of element.querySelectorAll('[data-gha-node]')) observer.observe(node)
    const copies = element.closest('.gha-view')?.querySelector('[data-gha-scope-measure]')
    if (copies) observer.observe(copies)
    return () => {
      observer.disconnect()
    }
  }, [container, ids])
  return sizes
}

/**
 * The width inside the stage, CSS px, as `useFitScale` fits to it: its scroll bar's gutter is always kept
 * (`scrollbar-gutter: stable`), so a scroll bar that comes and goes with what is drawn never changes the room it has,
 * nor the way it is drawn; 0 until measured, or while the stage isn't drawn (`key` is the stage's presence).
 */
export function useStageWidth(stage: RefObject<HTMLElement | null>, key: unknown): number {
  const [width, setWidth] = useState(0)
  useLayoutEffect(() => {
    const element = stage.current
    if (!element) return undefined
    const read = () => setWidth(element.clientWidth)
    read()
    const observer = new ResizeObserver(read)
    observer.observe(element)
    return () => {
      observer.disconnect()
    }
  }, [stage, key])
  return width
}

/** Space around the workflow, clear of what the host lays over the stage's top and bottom. */
export function useStagePadding(): {x: number; y: number; top: number} {
  const insetTop = useStageInsetTop()
  const insetBottom = useStageInsetBottom()
  // A host that says exactly what it overlays leaves both ends to the kit's `useCoveredPadding`.
  const covered = Boolean(useStageCover())
  const top = covered ? stagePadding : (insetTop ?? stagePadding)
  const y = covered ? stagePadding : Math.max(stagePadding, insetBottom ?? 0)
  return useMemo(() => ({x: stagePadding, y, top}), [y, top])
}
