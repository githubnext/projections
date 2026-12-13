// What a kit renderer draws, reported to its host (the renderer message `drawn`): each component that lays out part of
// the picture reports its part (`useDrawnPart`), and the shell sends the pane's total (`useDrawnReport`).
import {createContext, use, useCallback, useId, useLayoutEffect, useMemo, useRef} from 'react'
import type {RendererClient} from '@githubnext/projections-renderer-sdk/client'
import type {DrawnSize, InitPayload} from '@githubnext/projections-renderer-sdk/protocol'
import {drawnItem, drawsChange, totalDrawn, type DrawnChange} from '../drawn.js'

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
 * Reports one thing this component draws for a person to read on its own (a card, a row, a fold), drawn as a change
 * when `changed` (`drawsChange`), while `drawn`: a card a closed fold hides, say, isn't drawn, and reports that it draws
 * nothing (`drawnItem`). The kit's cards, table rows, groups and folds report themselves so; a renderer's own primitives
 * call it too.
 */
export function useDrawnItem(changed: boolean, drawn = true): void {
  useDrawnPart(drawnItem(changed, drawn))
}

/** Takes what a hidden part's contents report and drops it. */
const unseen: DrawnReporter = () => undefined

/**
 * The reporter for what a part holds (`DrawnContext`): its own while it is `drawn`, and none while it is hidden (a
 * card a closed fold takes, or one wholly faded out), so the tables, grids and parts mounted inside a hidden card
 * aren't counted among what the picture draws.
 */
export function useDrawnWithin(drawn: boolean): DrawnReporter | undefined {
  const report = use(DrawnContext)
  return drawn || !report ? report : unseen
}

/** What a card or group is given that says what it draws: its change, its diff mark and whether it holds changes. */
interface DrawnUnit {
  change?: DrawnChange | undefined
  mark?: DrawnChange | undefined
  holdsChanges?: boolean | undefined
}

/**
 * An `EntityCard` is one thing drawn, unless a closed fold hides it or it is wholly faded out, a change when it is one
 * or a changed relationship it is read with starts or ends at it (`joinsChanges`); returns the reporter for what it
 * holds (`useDrawnWithin`), which is none while the card is hidden.
 */
export function useDrawnCard({
  change,
  mark,
  holdsChanges,
  joinsChanges = false,
  folded,
  presence,
}: DrawnUnit & {joinsChanges?: boolean | undefined; folded: boolean; presence: number}): DrawnReporter | undefined {
  const drawn = !folded && presence > 0
  useDrawnItem(joinsChanges || drawsChange(change, mark, holdsChanges), drawn)
  return useDrawnWithin(drawn)
}

/** A `Group` that presents an item (with an `id` or a `change`) is one thing drawn; one that only titles what it holds isn't. */
export function useDrawnGroup({id, change, mark, holdsChanges}: DrawnUnit & {id?: string | undefined}): void {
  useDrawnItem(drawsChange(change, mark, holdsChanges), id !== undefined || change !== undefined)
}

/**
 * The shell's side of `useDrawnPart`: the total of every part, sent to the host once the parts reporting together have
 * reported (in a microtask, before the paint they are acknowledged with), again for every new document (the host clears
 * what it knew), and otherwise only when it changes. Opened on an item (`RendererFocus.id`), it says whether the picture
 * draws it (`focused`), as `focused` reads it from the page when the report is sent. A document no part has reported for sends nothing: the renderer
 * then breaks the contract that it says what it draws with every paint, which its host shows and the `drawn-reported`
 * check fails, so a renderer reports whatever it lays out beyond the kit's components. Once one has, losing its last
 * part sends an empty size rather than leaving the last one standing.
 */
export function useDrawnReport(
  client: RendererClient | undefined,
  init: InitPayload | undefined,
  focused?: () => boolean | undefined,
): DrawnReporter {
  const parts = useRef(new Map<string, DrawnSize>())
  const sent = useRef<{
    client: RendererClient
    init: InitPayload | undefined
    key: string
  }>(undefined)
  const pending = useRef(false)
  const latest = useRef({client, init, focused})
  useLayoutEffect(() => {
    latest.current = {client, init, focused}
  })
  const flush = useCallback(() => {
    pending.current = false
    const {client: current, init: document, focused: probe} = latest.current
    if (!current) return
    const last = sent.current
    const reported = last?.client === current && last.init === document
    // With no part left, a document that reported says it now draws nothing; one that never reported stays silent.
    if (!parts.current.size && !reported) return
    const counts = totalDrawn(parts.current.values())
    const opened = probe?.()
    const total = opened === undefined ? counts : {...counts, focused: opened}
    const key = `${total.items}/${total.changes}/${String(opened)}`
    if (reported && last.key === key) return
    sent.current = {client: current, init: document, key}
    current.drawn(total)
  }, [])
  const schedule = useCallback(() => {
    if (pending.current) return
    pending.current = true
    queueMicrotask(flush)
  }, [flush])
  // A new document (or client): what was drawn is sent again, the host having cleared it; and whether it opened on the
  // item the host's focus names, once that is known.
  useLayoutEffect(() => schedule(), [schedule, client, init, focused])
  // Opened on an item, whether it is drawn is read again after every commit (a frame sought to, a filter that lays
  // out less), though what is drawn may count the same; an unchanged answer sends nothing.
  useLayoutEffect(() => {
    if (focused) schedule()
  })
  return useMemo<DrawnReporter>(
    () => (part, size) => {
      if (size) parts.current.set(part, size)
      else parts.current.delete(part)
      schedule()
    },
    [schedule],
  )
}
