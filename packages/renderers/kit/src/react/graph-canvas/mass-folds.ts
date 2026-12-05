// The graph canvas's folds of mass changes: a dozen or more sibling cards removed (or added) together drawn as one card
// that counts them and opens in place (`foldMassChanges`).
import {useCallback, useMemo, useState} from 'react'
import type {Entity} from '@githubnext/projections-schemas'
import type {RendererFocus} from '@githubnext/projections-renderer-sdk/protocol'
import {foldMassChanges, foldMassSteps, isMassFold} from '../../mass-fold.js'
import type {EmphasisOf} from '../../emphasis.js'
import {useKindNoun} from '../kind-nouns.js'
import type {GraphCanvasProps} from './props.js'

const none: ReadonlySet<string> = new Set()

/**
 * The canvas's props with mass changes folded: the model and schedule with each fold's card and links in place of
 * what they stand for, a fold's card presenting its items (`aliases`, so the host's selection, hover and filter of one
 * find the card), and the host's selection and focus of a folded item moved onto its card. Activating a fold's card, or
 * a link drawn for it, opens or closes it; what the person opened stays open until the document changes. The props
 * pass through unchanged when nothing folds.
 */
export function useMassFolds(props: GraphCanvasProps): GraphCanvasProps {
  const noun = useKindNoun()
  const {model, comparing, locale} = props
  // Folds stay open while the same document is shown, the Changes scope's views of it included.
  const document = props.scope?.all ?? props.source ?? model
  const [opened, setOpened] = useState<{document: unknown; ids: ReadonlySet<string>}>({document, ids: none})
  const open = opened.document === document ? opened.ids : none
  const folding = useMemo(
    () => (comparing ? foldMassChanges(model, {open, noun, locale}) : undefined),
    [comparing, model, open, noun, locale],
  )
  const toggle = useCallback(
    (id: string) =>
      setOpened(previous => {
        const ids = new Set(previous.document === document ? previous.ids : none)
        if (ids.has(id)) ids.delete(id)
        else ids.add(id)
        return {document, ids}
      }),
    [document],
  )
  const folds = folding !== undefined && folding.folds.size > 0 ? folding : undefined
  // What the canvas lays out and frames keeps its identity while the folds and the renderer's props do.
  const onCard = useCallback((id: string) => folds?.folded.get(id) ?? id, [folds])
  const schedule = useMemo(() => (folds ? foldMassSteps(props.schedule, folds) : props.schedule), [folds, props.schedule])
  const request = props.focusRequest
  const focusRequest = useMemo<RendererFocus | undefined>(
    () => (request?.id === undefined ? request : {...request, id: onCard(request.id)}),
    [request, onCard],
  )
  const focus = useMemo(() => props.focus && {...props.focus, ids: new Set([...props.focus.ids].map(onCard))}, [props.focus, onCard])
  const visibleIds = useMemo(() => props.visibleIds && new Set([...props.visibleIds].map(onCard)), [props.visibleIds, onCard])
  // The fold a card or link opens: a link drawn for folded relationships opens the fold at its end.
  const foldOf = useMemo(() => {
    const found = new Map<string, string>()
    if (!folds) return found
    for (const row of folds.model.relationships) {
      if (!isMassFold(row.id)) continue
      const item = row.before ?? row.after
      if (!item) continue
      const fold = [item.from, item.to].find(end => folds.folds.has(end))
      if (fold !== undefined) found.set(row.id, fold)
    }
    for (const id of folds.folds.keys()) found.set(id, id)
    return found
  }, [folds])
  const rows = useMemo(
    () => new Map<string, Parameters<EmphasisOf>[0]>([...model.entities, ...model.relationships].map(row => [row.id, row])),
    [model],
  )
  if (!folds) return props
  const {onSelect, synthetic, syntheticAction, aliases, prose} = props
  const emphasis: EmphasisOf = (change, id = change.id) => {
    const standing = id === undefined ? undefined : folds.stands.get(id)
    if (!standing) return props.emphasis(change, id)
    return Math.max(0, ...standing.map(row => props.emphasis(rows.get(row) ?? change, row)))
  }
  return {
    ...props,
    model: folds.model,
    schedule,
    emphasis,
    source: document,
    selectedId: props.selectedId === null ? null : onCard(props.selectedId),
    focusRequest,
    ...(props.focus === undefined ? {} : {focus}),
    ...(visibleIds ? {visibleIds} : {}),
    onSelect: (id: string | null) => {
      const fold = id === null ? undefined : foldOf.get(id)
      if (fold === undefined) onSelect(id)
      else toggle(fold)
    },
    // A fold's links stand for relationships the card presents: drawn, and opening the fold, but no item of the host's.
    synthetic: (id: string) => (isMassFold(id) && !folds.folds.has(id)) || (synthetic?.(id) ?? false),
    syntheticAction: (entity: Entity) => {
      const fold = folds.folds.get(entity.id)
      if (!fold) return syntheticAction?.(entity)
      return {label: fold.open ? fold.label : `Show ${fold.label}`, expanded: fold.open}
    },
    aliases: (id: string) => {
      const fold = folds.folds.get(id)
      if (!fold) return aliases?.(id)
      if (fold.open) return undefined
      return [...fold.presents, ...fold.presents.flatMap(member => aliases?.(member) ?? [])]
    },
    prose: (entity: Entity) => folds.folds.has(entity.id) || (prose?.(entity) ?? false),
  }
}
