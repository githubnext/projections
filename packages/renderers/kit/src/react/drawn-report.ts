// What a kit renderer draws, reported to its host (the renderer message `drawn`): each component that lays out part of
// the picture reports its part (`useDrawnPart`), and the shell sends the pane's total (`useDrawnReport`).
import {createContext, use, useCallback, useId, useLayoutEffect, useMemo, useRef} from 'react'
import type {RendererClient} from '@githubnext/projections-renderer-sdk/client'
import type {DrawnSize, InitPayload} from '@githubnext/projections-renderer-sdk/protocol'
import {totalDrawn} from '../drawn.js'

/** Takes each part's size, `undefined` once the part is no longer drawn. */
export type DrawnReporter = (part: string, size: DrawnSize | undefined) => void

/** The shell's reporter of what the picture draws; absent outside a kit renderer. */
export const DrawnContext = createContext<DrawnReporter | undefined>(undefined)

/**
 * Reports `size` (see `drawnSize`) as what this component draws of the pane's picture, until it unmounts or reports
 * `undefined`. A component that lays out what the renderer draws calls it, as the graph canvas does; the shell sends
 * the total of every part. Reported as the layout commits, so the host has it before the paint is acknowledged.
 */
export function useDrawnPart(size: DrawnSize | undefined): void {
  const report = use(DrawnContext)
  const part = useId()
  const items = size?.items
  const changes = size?.changes
  useLayoutEffect(() => {
    if (!report) return undefined
    report(part, items === undefined || changes === undefined ? undefined : {items, changes})
    return () => report(part, undefined)
  }, [report, part, items, changes])
}

/**
 * The shell's side of `useDrawnPart`: the total of every part, sent to the host once the parts reporting together have
 * reported (in a microtask, before the paint they are acknowledged with), again for every new document (the host clears
 * what it knew), and otherwise only when it changes. Nothing is sent while no part reports, so a renderer that draws
 * without one says nothing and its host falls back to the comparison's own counts.
 */
export function useDrawnReport(client: RendererClient | undefined, init: InitPayload | undefined): DrawnReporter {
  const parts = useRef(new Map<string, DrawnSize>())
  const sent = useRef<{
    client: RendererClient
    init: InitPayload | undefined
    key: string
  }>(undefined)
  const pending = useRef(false)
  const latest = useRef({client, init})
  useLayoutEffect(() => {
    latest.current = {client, init}
  })
  const flush = useCallback(() => {
    pending.current = false
    const {client: current, init: document} = latest.current
    if (!current || !parts.current.size) return
    const total = totalDrawn(parts.current.values())
    const key = `${total.items}/${total.changes}`
    const last = sent.current
    if (last?.client === current && last.init === document && last.key === key) return
    sent.current = {client: current, init: document, key}
    current.drawn(total)
  }, [])
  const schedule = useCallback(() => {
    if (pending.current) return
    pending.current = true
    queueMicrotask(flush)
  }, [flush])
  // A new document (or client): what was drawn is sent again, the host having cleared it.
  useLayoutEffect(() => schedule(), [schedule, client, init])
  return useMemo<DrawnReporter>(
    () => (part, size) => {
      if (size) parts.current.set(part, size)
      else parts.current.delete(part)
      schedule()
    },
    [schedule],
  )
}
