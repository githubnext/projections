// The renderer's own details of the selection (`MountOptions.details`), sent to the host as they change.
import {useEffect, useMemo, useRef} from 'react'
import type {RendererClient} from '@githubnext/projections-renderer-sdk/client'
import type {ControlValue, RendererDetails} from '@githubnext/projections-renderer-sdk/protocol'
import type {ComparisonModel} from '../../model.js'
import type {DetailsOf} from './props.js'

/** What `useDetailsReport` describes: the document, the selection and what the details may depend on. */
export interface DetailsSource {
  model: ComparisonModel | undefined
  /** The selection ID, or `null`. */
  selected: string | null
  /** The row a part belongs to, for a part's selection. */
  partOf: (id: string) => string | undefined
  controls: Record<string, ControlValue>
  rendererName: string | undefined
  /**
   * Whether this frame speaks for the view: not a held Before pane, whose After pane beside it describes the same
   * selection from the same document, so the host hears it once.
   */
  speaks: boolean
}

/**
 * The details of the selection, by its row: the row the selection names, else the row a selected part belongs to.
 * `undefined` when nothing is selected, nothing describes it, or the renderer describes nothing of its own.
 */
export function selectionDetails(details: DetailsOf | undefined, source: DetailsSource): RendererDetails | undefined {
  const {model, selected} = source
  if (!details || !model || selected === null) return undefined
  const find = (id: string | undefined) =>
    id === undefined ? undefined : (model.entities.find(row => row.id === id) ?? model.relationships.find(row => row.id === id))
  const row = find(selected) ?? find(source.partOf(selected))
  if (!row || source.rendererName === undefined) return undefined
  const context = {
    id: selected,
    model,
    comparing: model.mode === 'comparison',
    controls: source.controls,
    rendererName: source.rendererName,
  }
  return {id: selected, sections: [...(details(row, context) ?? [])]}
}

/**
 * Sends the host the renderer's own details of the selection (`MountOptions.details`) whenever they change: a new
 * selection, document or control value. Each is sent once per document; a selection the renderer has nothing for is sent with no
 * sections, so the host shows its own. A frame that doesn't speak for the view (`DetailsSource.speaks`) sends none.
 */
export function useDetailsReport(client: RendererClient | undefined, details: DetailsOf | undefined, source: DetailsSource): void {
  const {model, selected, partOf, controls, rendererName, speaks} = source
  const described = useMemo(
    () => (speaks ? selectionDetails(details, {model, selected, partOf, controls, rendererName, speaks}) : undefined),
    [details, model, selected, partOf, controls, rendererName, speaks],
  )
  // What was sent last, and to which connection about which document: a new document clears the host's report, so its
  // details are sent again even when they read the same.
  const sent = useRef<{client: RendererClient; model: ComparisonModel | undefined; json: string} | undefined>(undefined)
  useEffect(() => {
    if (!client || !described) return
    const json = JSON.stringify(described)
    const last = sent.current
    if (last?.client === client && last.model === model && last.json === json) return
    sent.current = {client, model, json}
    client.details(described)
  }, [client, described, model])
}
